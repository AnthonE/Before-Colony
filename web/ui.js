// The page around the game: the front screen, the menu, the controls sheet, the reconnect banner,
// the "click to fly" prompt and toasts. It decides nothing. It draws what the game sends through
// bcUi.update(view) and pushes what the player does onto bcInbox, which the game drains every
// frame (crates/bc-client/src/page.rs).
(() => {
  "use strict";
  const inbox = (window.bcInbox = window.bcInbox || []);
  // Nothing is sent before the game is up to take it (`ready`): a click while it downloads would
  // wait in the inbox and sound with all the others the moment it starts.
  const send = (cmd, extra) => ready && inbox.push(Object.assign({ cmd }, extra || {}));
  const $ = (id) => document.getElementById(id);
  const show = (el, on) => el && el.classList.toggle("hidden", !on);
  const canvas = () => $("bc");

  let view = { screen: "title", panel: "none", help: false };
  const SIGNING = "APPROVE THE SIGN-IN IN YOUR WALLET…\nIt proves the address is yours. It authorizes nothing and moves no funds.";
  let frames = [];
  let chosen = "altair";
  // `?autoplay=1` (or an `?autopilot=` not told `autoplay=0`) skips the title: the game's config.rs
  // reads it the same way, and says so again in `init`.
  const query = new URLSearchParams(location.search);
  let autoplay = query.get("autoplay") === "1" || (!!query.get("autopilot") && query.get("autoplay") !== "0");
  let toastSeq = 0;
  let helpWas = false;
  let toastTimer = null;
  let newsSeq = 0;
  let newsTimer = null;
  let debriefSeq = 0;
  let debriefTimer = null;
  // Survival rules (the server's /status says): the title has no frame to choose.
  let survival = false;
  // The front screen: the game has sent `init` (LAUNCH and SETTINGS work), the download has failed,
  // how far it has got (null: unknown), and the pane picked.
  let ready = false;
  let bootFailed = false;
  let loadFill = null;
  let pane = "play";

  // --- The front screen's suits: a plate each, and what the chosen one carries under them. ---
  function renderFrames() {
    const box = $("frames");
    box.textContent = "";
    for (const f of frames) {
      const card = document.createElement("button");
      card.type = "button";
      card.className = "frame" + (f.slug === chosen ? " chosen" : "");
      card.setAttribute("role", "radio");
      card.setAttribute("aria-checked", String(f.slug === chosen));
      card.dataset.slug = f.slug;
      const name = document.createElement("div");
      name.className = "name";
      name.textContent = f.name;
      const des = document.createElement("div");
      des.className = "designation";
      des.textContent = f.designation + (f.orrery ? " · ORRERY" : "");
      card.append(name, des);
      card.addEventListener("click", () => {
        chosen = f.slug;
        renderFrames();
      });
      box.append(card);
    }
    const f = frames.find((x) => x.slug === chosen);
    const kit = $("frame-kit");
    kit.textContent = "";
    if (!f) return;
    const arms = document.createElement("div");
    arms.className = "kit";
    arms.textContent = f.weapons.join(" · ");
    kit.append(arms);
    if (f.special) {
      const sp = document.createElement("div");
      sp.className = "special";
      keyed(sp, "H  " + f.special);
      kit.append(sp);
    }
  }

  // The sections of a long column, as chips that scroll to them (`data-jump`: the section's number).
  function jumps(titles) {
    const row = document.createElement("div");
    row.className = "chips";
    titles.forEach((t, k) => {
      const b = document.createElement("button");
      b.type = "button";
      b.textContent = t;
      b.dataset.jump = String(k);
      row.append(b);
    });
    return row;
  }

  function renderControls(groups) {
    const box = $("controls-list");
    box.textContent = "";
    box.append(jumps(groups.map((g) => g.title)));
    for (const g of groups) {
      const section = document.createElement("section");
      const h = document.createElement("h3");
      h.textContent = g.title;
      const table = document.createElement("table");
      for (const [keys, action] of g.rows) {
        const tr = document.createElement("tr");
        const k = document.createElement("td");
        k.className = "keys";
        k.textContent = keys;
        const a = document.createElement("td");
        a.textContent = action;
        tr.append(k, a);
        table.append(tr);
      }
      section.append(h, table);
      box.append(section);
    }
    // The front screen's CONTROLS: the same sheet.
    $("front-controls").replaceChildren(...[...box.children].map((n) => n.cloneNode(true)));
  }

  // --- The wallet: the same calls as Gates' page and the platform's own (has, accounts, connect,
  // sign). The page never writes the sign-in text: the game does (bc-auth), because the server
  // rebuilds the same bytes to verify them. This only hands a finished string to the wallet, which
  // shows it to the person approving it.
  //
  // Every wallet in the browser, not only `window.ethereum` (Gates' `app.js`, "the wallet"): with
  // two extensions installed only one wins that slot, so EIP-6963 has each wallet announce itself.
  // One wallet is used as is, several are a picker, and the pick is kept by the wallet's `rdns`. A
  // phone wallet (WalletConnect) comes from the platform's `js/wallet-config.js` once it carries a
  // project ID. The pick and the sign-out are the platform's own keys (`elo.wallet`,
  // `elo.signedout`): served from elopros.com, signed in at the store is signed in here, and flying
  // as a guest signs out of both. ---
  const short = (a) => String(a).slice(0, 6) + "…" + String(a).slice(-4);
  const SITE = location.hostname === "elopros.com" ? "" : "https://elopros.com";
  const WALLET_PICK = "elo.wallet";
  const SIGNED_OUT = "elo.signedout";
  const PHONE = "walletconnect"; // the remembered pick for a phone wallet
  const SOLANA = "solana"; // the remembered pick for a Solana wallet
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const stored = (key) => {
    try {
      return localStorage.getItem(key) || "";
    } catch {
      return "";
    }
  };
  const store = (key, value) => {
    try {
      if (value) localStorage.setItem(key, value);
      else localStorage.removeItem(key);
    } catch {}
  };
  const signedOut = () => stored(SIGNED_OUT) === "1";

  let started = false; // an announcement before start only queues
  const announced = [];
  window.addEventListener("eip6963:announceProvider", (e) => {
    const d = e.detail;
    if (!d || !d.provider || typeof d.provider.request !== "function") return;
    if (announced.some((a) => a.provider === d.provider || (a.info.uuid && d.info && a.info.uuid === d.info.uuid))) return;
    announced.push({ info: d.info || {}, provider: d.provider });
    if (started) walletAppeared();
  });
  window.addEventListener("ethereum#initialized", () => {
    if (started) walletAppeared();
  });
  // Wallets already in the page answer at once; later ones announce themselves when they load.
  window.dispatchEvent(new Event("eip6963:requestProvider"));

  // The phone wallet's config and bundle, from the platform.
  let walletCfg = null;
  function loadWalletConfig() {
    return new Promise((done) => {
      const s = document.createElement("script");
      // /js/ sits behind a four-hour edge cache; ten minutes is soon enough.
      s.src = SITE + "/js/wallet-config.js?v=" + Math.floor(Date.now() / 600000);
      s.addEventListener("load", () => {
        walletCfg = window.ELO_WALLET_CONFIG || null;
        done();
      });
      s.addEventListener("error", () => done());
      document.head.append(s);
    });
  }
  const phoneOn = () => !!walletCfg
    && /^[0-9a-f]{32}$/i.test(String(walletCfg.walletconnectProjectId || ""))
    && /^\/js\/vendor\/[\w.-]+\.js$/.test(String(walletCfg.walletconnectScript || ""));
  let phoneKit = null;
  function phone() {
    if (!phoneKit) {
      phoneKit = new Promise((ok, no) => {
        if (window.EloWalletConnect) return ok(window.EloWalletConnect);
        const s = document.createElement("script");
        s.src = SITE + walletCfg.walletconnectScript;
        s.addEventListener("load", () => (window.EloWalletConnect
          ? ok(window.EloWalletConnect) : no(new Error("the phone-wallet module did not load"))));
        s.addEventListener("error", () => no(new Error("the phone-wallet module did not load")));
        document.head.append(s);
      }).catch((err) => {
        phoneKit = null;
        throw err;
      });
    }
    return phoneKit;
  }
  const phoneOpts = () => ({ projectId: walletCfg.walletconnectProjectId, url: location.origin });

  // A wallet in `window.ethereum` that announces nothing, named by its flags. Rabby and others also
  // set isMetaMask, so MetaMask is asked last.
  function legacyName(p) {
    return p.isRabby ? "Rabby Wallet" : p.isPhantom ? "Phantom" : p.isCoinbaseWallet ? "Coinbase Wallet"
      : p.isBraveWallet ? "Brave Wallet" : p.isTrust || p.isTrustWallet ? "Trust Wallet"
      : p.isOkxWallet || p.isOKExWallet ? "OKX Wallet" : p.isMetaMask ? "MetaMask" : "Browser wallet";
  }
  // Every row to offer: { name, icon, rdns, provider, phone? }.
  function wallets() {
    const out = announced.length
      ? announced.map((a) => ({
        name: String(a.info.name || "Wallet"),
        icon: String(a.info.icon || ""),
        rdns: String(a.info.rdns || ""),
        provider: a.provider,
      }))
      : window.ethereum ? [{ name: legacyName(window.ethereum), icon: "", rdns: "", provider: window.ethereum }] : [];
    if (phoneOn()) out.push({ name: "Phone wallet", icon: "", rdns: PHONE, provider: null, phone: true });
    if (solana()) out.push({ name: `${solana().isPhantom ? "Phantom" : "Wallet"} (Solana)`, icon: "", rdns: SOLANA, provider: null, solana: true });
    return out;
  }

  // A Solana wallet: Phantom's own object, or the one in `window.solana` (Backpack, Solflare…). It has
  // no EIP-1193 side, so it signs through `signSolana`; the Ethereum account in the same extension
  // is its own row above.
  function solana() {
    const s = (window.phantom && window.phantom.solana) || window.solana;
    return s && typeof s.signMessage === "function" && typeof s.connect === "function" ? s : null;
  }

  let provider = null; // the EIP-1193 provider this page signs with
  let providerIsPhone = false;
  const watched = new WeakSet();
  // `rdns` undefined leaves the remembered pick alone (a silent resume).
  function useWallet(p, rdns, isPhone = false) {
    provider = p;
    providerIsPhone = isPhone;
    if (rdns !== undefined) store(WALLET_PICK, rdns);
    if (typeof p.on !== "function" || watched.has(p)) return;
    watched.add(p);
    // Somebody switches account in the extension while the page is open. A provider event may not
    // sign a guest back in: some wallets fire it on unlock and on tab focus.
    p.on("accountsChanged", (a) => {
      if (p === provider) setAddress(signedOut() ? null : (a && a[0]) || null);
    });
    // The phone ended the session.
    if (isPhone) {
      p.on("disconnect", () => {
        if (p !== provider) return;
        provider = null;
        providerIsPhone = false;
        store(WALLET_PICK, "");
        setAddress(null);
      });
    }
  }

  // The remembered wallet if it is here, the only one if there is one, otherwise the picker. Null
  // when the player closes it.
  async function pickWallet() {
    const all = wallets();
    const kept = stored(WALLET_PICK);
    const known = kept && all.find((w) => w.rdns === kept);
    if (known) return known;
    if (all.length === 1 && (all[0].provider || all[0].solana)) return all[0];
    if (!all.length) return null;
    return askWhich(all);
  }

  function askWhich(all) {
    const dlg = $("wallet-pick");
    return new Promise((done) => {
      let chosen = null;
      $("wallet-list").replaceChildren(...all.map((w) => {
        const b = document.createElement("button");
        b.type = "button";
        // EIP-6963 icons are data URIs, which the store's img-src allows.
        if (/^data:image\//.test(w.icon)) {
          const img = document.createElement("img");
          img.alt = "";
          img.src = w.icon;
          b.append(img);
        } else {
          const ph = document.createElement("span");
          ph.className = "ph";
          b.append(ph);
        }
        const t = document.createElement("span");
        t.textContent = w.name;
        if (w.phone) {
          const sm = document.createElement("small");
          sm.textContent = "Scan a code with your wallet app";
          t.append(sm);
        }
        b.append(t);
        b.addEventListener("click", () => {
          chosen = w;
          dlg.close();
        });
        return b;
      }));
      dlg.addEventListener("close", () => done(chosen), { once: true });
      dlg.showModal();
    });
  }

  // -32002 is a request already open (usually a window behind the browser); otherwise the wallet's
  // own words are the useful thing to show.
  const walletSaid = (err) => err && err.code === -32002
    ? "your wallet already has a request open: check its window, then try again."
    : (err && err.message) || String(err);
  const lower = (list) => (list || []).map((a) => String(a).toLowerCase());
  const wallet = {
    has: () => wallets().length > 0,
    async accounts(p = provider) {
      if (!p) return [];
      try {
        return (await p.request({ method: "eth_accounts" })) || [];
      } catch {
        return [];
      }
    },
    async connect() {
      const w = await pickWallet();
      if (!w && wallet.has()) throw Object.assign(new Error("no wallet picked"), { cancelled: true });
      if (!w) throw new Error("this browser has no wallet extension");
      if (w.solana) {
        const got = await solana().connect();
        const a = String((got && got.publicKey) || solana().publicKey || "");
        if (!a) throw new Error("the wallet gave no account");
        provider = null;
        store(WALLET_PICK, SOLANA);
        return a;
      }
      const p = w.phone ? await (await phone()).connect(phoneOpts()) : w.provider;
      const a = await p.request({ method: "eth_requestAccounts" });
      if (!a || !a[0]) throw new Error("the wallet gave no account");
      useWallet(p, w.rdns, !!w.phone);
      return a[0];
    },
    // A wallet switched to another account since Connect would otherwise fail with an error
    // naming nothing anyone can act on.
    async sign(message, address) {
      if (!provider) throw new Error("no wallet is connected. Connect one, then try again.");
      const want = String(address || "").toLowerCase();
      let have = lower(await wallet.accounts());
      // A locked wallet answers [] to the silent read; asking for accounts opens its unlock screen.
      if (want && !have.length) {
        try {
          have = lower(await provider.request({ method: "eth_requestAccounts" }));
        } catch (err) {
          throw new Error(walletSaid(err));
        }
      }
      if (want && !have.length) throw new Error("the wallet is locked or not connected to this page. Open it and try again.");
      if (want && !have.includes(want)) {
        throw new Error(`your wallet is on ${short(have[0])}, and this asks ${short(want)} to sign. ` +
          "Switch the wallet to that account and try again.");
      }
      const hex = "0x" + Array.from(new TextEncoder().encode(message))
        .map((b) => b.toString(16).padStart(2, "0")).join("");
      let sig;
      try {
        sig = await provider.request({ method: "personal_sign", params: [hex, address] });
      } catch (err) {
        throw new Error(walletSaid(err));
      }
      // A smart-contract wallet (Safe, Argent, a passkey account) answers with a longer proof the
      // server can't check against the address: say so, rather than "isn't a signature".
      if (typeof sig === "string" && sig.replace(/^0x/, "").length > 130) {
        throw new Error("this wallet signs as a smart contract, and signing in needs an account's own " +
          "signature: use an account wallet (MetaMask, Rabby…), or fly as a guest.");
      }
      return sig;
    },
    // A Solana wallet signs the text's bytes as they are; the answer is 64 bytes, in `0x…` hex.
    // Base58 addresses are compared as written: case is part of them.
    async signSolana(message) {
      const s = solana();
      if (!s) throw new Error("no Solana wallet is connected. Connect one, then try again.");
      try {
        if (!s.publicKey) await s.connect();
        const have = String(s.publicKey || "");
        if (address && have !== address) {
          throw new Error(`your wallet is on ${short(have)}, and this asks ${short(address)} to sign. ` +
            "Switch the wallet to that account and try again.");
        }
        const got = await s.signMessage(new TextEncoder().encode(message));
        const bytes = got && got.signature ? got.signature : got;
        return "0x" + Array.from(bytes).map((b) => b.toString(16).padStart(2, "0")).join("");
      } catch (err) {
        throw new Error(walletSaid(err));
      }
    },
  };
  window.bcWallet = wallet;

  let address = null; // who they sign in as, or null: a guest
  let viaElo = false; // `address` came from an Elo Pros pass, not a wallet here
  function setAddress(a) {
    address = a ? String(a) : null;
    viaElo = false;
    pass = "";
    showWallet();
  }

  // --- Sign in with Elo Pros (`elo-signin-1.js`): Steam, Discord, Google, GitHub or a wallet on
  // either chain. The server hands out a nonce (`/nonce`), Elo Pros signs a pass naming it, and the
  // pass goes with the Hello; the server checks it offline (`bc_auth::verify_pass`). The popup has
  // to open on the click itself, so a nonce is fetched ahead and kept fresh. ---
  const NONCE_EVERY_MS = 4 * 60 * 1000;
  const ACCOUNT = /^acct_[0-9a-f]{20}$/;
  const SERVER_HTTP = query.get("http") || (window.BC_SERVER && window.BC_SERVER.http) || "";
  let passNonce = "";
  let pass = ""; // a pass in hand, good for one join
  async function freshNonce() {
    try {
      passNonce = (await (await fetch(SERVER_HTTP + "nonce")).json()).nonce || "";
    } catch {
      passNonce = "";
    }
    show($("elo-button"), !!passNonce);
  }
  async function signInWithElo() {
    const sdk = window.EloSignIn;
    if (!sdk || !passNonce) return showWallet("Sign-in with Elo Pros is unavailable right now.");
    try {
      const res = await sdk.popup({ game: "before-colony", nonce: passNonce });
      const text = atob(res.pass.split(".")[0].replace(/-/g, "+").replace(/_/g, "/"));
      const line = (name) => (new RegExp(`\\n${name}: (\\S+)`).exec(text) || [])[1];
      const wallet = line("wallet");
      provider = null;
      store(SIGNED_OUT, "");
      setAddress(wallet && wallet !== "none" ? wallet : line("id"));
      pass = res.pass;
      viaElo = true;
      showWallet();
    } catch (e) {
      if (!e || e.code !== "cancelled") showWallet((e && e.message) || "Sign-in with Elo Pros didn't finish.");
    } finally {
      freshNonce();
    }
  }
  // The token a reload comes back on (`bc_client::session`), and whose it is.
  function kept() {
    try {
      return String(sessionStorage.getItem("bc.resume") || "").split(" ")[0];
    } catch {
      return "";
    }
  }

  function showWallet(note) {
    const account = $("wallet-account");
    const button = $("wallet-button");
    if (!account || !button) return;
    button.disabled = !wallet.has();
    if (address) {
      const who = ACCOUNT.test(address) ? "Your Elo Pros account" : short(address);
      account.textContent = note || `${who} · signed in, your suit stays in the sector when you leave`;
      button.textContent = "CHANGE WALLET";
    } else if (!wallet.has()) {
      account.textContent = note || "Guest: your suit is lost when you leave. (No wallet extension here: sign in with Elo Pros to keep it.)";
    } else {
      account.textContent = note || "Guest: your suit is lost when you leave.";
      button.textContent = "CONNECT WALLET";
    }
    account.classList.toggle("error", !!note);
    show($("guest-button"), !!address);
  }

  // Already signed in, silently (never a prompt): the remembered wallet first, then the one in
  // `window.ethereum`, then any other that already lets this page see an account. MetaMask answers
  // [] for the first moments of a page and the real account after, so a miss is asked again. Two
  // may run at once (a late wallet starts its own), so each re-checks `address` after every await.
  async function resume() {
    if (signedOut()) return;
    // Signed in with no wallet here, on a token this tab kept: nothing to ask anyone.
    const back = kept();
    if (back && !address && !back.startsWith("0x") && (ACCOUNT.test(back) || !solana())) {
      setAddress(back);
      viaElo = true;
      return;
    }
    if (stored(WALLET_PICK) === SOLANA && solana()) {
      try {
        const got = await solana().connect({ onlyIfTrusted: true });
        const a = String((got && got.publicKey) || solana().publicKey || "");
        if (a && !address && !signedOut()) return setAddress(a);
      } catch {} // not trusted yet: Connect asks
    }
    if (stored(WALLET_PICK) === PHONE && phoneOn()) {
      try {
        const p = await (await phone()).restore(phoneOpts());
        const a = p && p.accounts && p.accounts[0];
        if (a && !address && !signedOut()) {
          useWallet(p, undefined, true);
          return setAddress(a);
        }
      } catch {} // no session, or the relay is away: the extensions below
    }
    for (const wait of [0, 400, 1500]) {
      if (wait) await sleep(wait);
      if (address || signedOut()) return;
      const all = wallets().filter((w) => w.provider);
      const kept = stored(WALLET_PICK);
      const order = all.filter((w) => kept && w.rdns === kept)
        .concat(all.filter((w) => w.provider === window.ethereum), all);
      for (const w of order) {
        const a = (await wallet.accounts(w.provider))[0];
        if (address || signedOut()) return;
        if (a) {
          useWallet(w.provider);
          return setAddress(a);
        }
      }
    }
  }

  // A wallet that injected after the page started.
  function walletAppeared() {
    showWallet();
    if (!address) resume();
  }

  async function connectWallet() {
    const button = $("wallet-button");
    button.disabled = true;
    // CHANGE WALLET asks which again.
    if (address) store(WALLET_PICK, "");
    try {
      const a = await wallet.connect();
      store(SIGNED_OUT, "");
      setAddress(a);
    } catch (e) {
      showWallet(e && e.cancelled ? undefined : walletSaid(e));
    }
    button.disabled = !wallet.has();
  }

  // PLAY AS GUEST: the platform's sign-out. Most wallets can't revoke a site's access, so the flag
  // is what keeps a silent resume from undoing it; a phone session is ended rather than left paired.
  async function flyAsGuest() {
    store(SIGNED_OUT, "1");
    store(WALLET_PICK, "");
    const wasPhone = providerIsPhone;
    provider = null;
    providerIsPhone = false;
    setAddress(null);
    if (wasPhone && window.EloWalletConnect) {
      try {
        await window.EloWalletConnect.disconnect();
      } catch {}
    }
  }

  function launch(e) {
    if (e) e.preventDefault();
    if (!ready) return;
    // An Elo Pros sign-in is one pass, and a used one is gone. With no token to come back on, it's
    // asked for again rather than dialled and refused.
    if (viaElo && !pass && kept() !== address) {
      setAddress(null);
      return showWallet("Your Elo Pros sign-in ran out: sign in again.");
    }
    send("sfx", { cue: "confirm" });
    send("play", { name: $("callsign").value.trim(), frame: chosen, address: address || "", pass });
    pass = "";
    canvas()?.focus();
  }

  // --- The front screen (#title): one column, the world to the right of it. In it the wordmark, LAUNCH
  // and the other choices, and who you fly as; THE COLONY and CONTROLS are pages of the same column.
  // In the game it's up before the game is: the client downloads behind it (boot.js tells each
  // step, `bc-boot`), LAUNCH fills as it comes and opens once the game has said who it is (`init`).
  // With `?autoplay` it's only the link's state. ---
  function openPane(name) {
    pane = name;
    for (const p of document.querySelectorAll("#title .front-pane")) show(p, p.dataset.pane === name);
    if (name !== "controls") askStatus();
  }

  // LAUNCH: filling while the game loads, then what the link's state makes it.
  function drawLaunch() {
    const s = view.screen;
    const b = $("launch-button");
    b.disabled = !ready || s === "connecting";
    $("launch-word").textContent = !ready ? "LOADING"
      : s === "connecting" ? "CONNECTING"
      : s === "failed" && view.retryable ? "RETRY"
      : "LAUNCH";
    b.classList.toggle("filling", !ready);
    b.style.setProperty("--fill", ready ? "1" : String(loadFill ?? 0));
    // (With ?autoplay, only once something has failed, with the form.)
    show(b, (!autoplay || s === "failed") && !bootFailed && !(s === "failed" && view.reload));
    $("title-settings").disabled = !ready;
  }

  // The download's steps: LAUNCH fills, and under it the step it's on.
  function loadLine(text) {
    const line = $("front-load-line");
    line.textContent = text || "";
    line.classList.toggle("error", bootFailed);
    show(line, !!text);
  }
  window.addEventListener("bc-boot", (e) => {
    const d = e.detail || {};
    if (d.done) {
      $("title").classList.add("live");
      return loadLine("");
    }
    if (d.failed) bootFailed = true;
    loadLine(d.line);
    if (!d.failed) loadFill = d.fraction;
    drawLaunch();
  });

  // What the sector's server says of itself (`/status`): its rules (survival has no suit to pick)
  // and who's up. Asked as the page opens, again when a pane wants it,
  // at most every 15 s.
  let statusAt = 0;
  function askStatus() {
    // The gallery's servers are made up (`front`); there's none to ask.
    if (query.has("gallery") || Date.now() - statusAt < 15000) return;
    statusAt = Date.now();
    fetch(window.bcServer ? window.bcServer.url("status") : "status", { cache: "no-store" })
      .then((r) => (r.ok ? r.json() : null))
      .then(applyStatus, () => applyStatus(null));
  }

  const plural = (n, one) => `${fmt(n)} ${one}${n === 1 ? "" : "s"}`;
  function serverHost() {
    const srv = window.bcServer;
    if (srv && srv.wt) return srv.wt.replace(/:\d+$/, "");
    return location.host || "this page's server";
  }

  function applyStatus(st) {
    const game = st && st.game;
    if (st) {
      survival = (game?.rules ?? st.rules) === "survival";
      show($("frames-field"), !survival);
    }
    // (A new pilot wakes on the street, in the ring's town, unless the server starts them in the bay.)
    const town = survival && game?.start === "town";
    show($("colony-arrival"), survival);
    $("colony-woke").textContent = town
      ? "You woke on the street of the ring's town, at Hub Gate's lift, with a pilot's reflexes, an " +
        "advance of 2,000 credits and memories of another world. A worn-out Argo stands in your bay, up " +
        "the spoke."
      : "You woke in a hangar bay in its docking hub with a pilot's reflexes, a worn-out Argo in the " +
        "gantry, an advance of 2,000 credits and memories of another world.";

    // The server: its name, and who's out there (or that it doesn't answer).
    const host = serverHost();
    const local = /^(localhost|127\.|\[::1\])/.test(host);
    $("server-row").classList.toggle("down", !st);
    $("server-name").textContent = local ? "LOCAL SERVER" : "THE FIRST COLONY";
    const pilots = st?.net?.humans_active ?? 0;
    const agents = st?.net?.agents_active ?? 0;
    const rules = !game ? []
      : [survival ? "SURVIVAL" : "ARCADE", game.flight === "real" ? "REAL FLIGHT" : "ANIME FLIGHT"];
    $("server-line").textContent = !st ? "No answer"
      : `${[pilots || !agents ? plural(pilots, "pilot") : "", agents ? plural(agents, "agent") : ""].filter(Boolean).join(", ")} out there now`;

    // THE COLONY: the sector now.
    const now = $("colony-now");
    now.textContent = "";
    if (!st) {
      now.textContent = "The server doesn't answer right now.";
    } else {
      const rows = [
        ["SERVER", host],
        ["RULES", rules.join(" · ") || "—"],
        ["PILOTS UP", fmt(pilots)],
        ["AGENTS UP", fmt(agents)],
      ];
      for (const [k, val] of rows) {
        const row = document.createElement("div");
        const a = document.createElement("span");
        const b = document.createElement("span");
        a.textContent = k;
        b.textContent = val;
        row.append(a, b);
        now.append(row);
      }
    }
  }

  // The gallery's way in (gallery.js): a pane, a download part-way, what a server says.
  function front(f) {
    if (!f) return;
    if ("status" in f) applyStatus(f.status);
    ready = f.loading == null;
    loadFill = f.loading ?? null;
    loadLine(ready ? "" : f.line);
    openPane(f.pane || "play");
    drawLaunch();
  }

  // --- The colony's radio (crates/bc-client/src/chat.rs): the latest lines, for a while after one
  // comes in, and while the line is open, focused to type on. ---
  let radioSeq = 0;
  let radioTimer = null;
  function renderRadio(v) {
    const box = $("chat");
    const input = $("chat-input");
    if (v.radioSeq !== radioSeq) {
      radioSeq = v.radioSeq;
      $("chat-log").replaceChildren(...(v.radio || []).map(([from, text]) => {
        const line = document.createElement("div");
        const who = document.createElement("span");
        who.className = "from";
        who.textContent = from;
        line.append(who, " ", text);
        return line;
      }));
      if (radioSeq > 0) {
        box.classList.add("recent");
        clearTimeout(radioTimer);
        radioTimer = setTimeout(() => box.classList.remove("recent"), 15000);
      }
    }
    const open = v.screen === "playing" && !!v.chat;
    box.classList.toggle("playing", v.screen === "playing");
    box.classList.toggle("open", open);
    if (open && document.activeElement !== input) {
      input.focus();
    } else if (!open && document.activeElement === input) {
      input.value = "";
      input.blur();
      canvas()?.focus();
    }
  }

  // What a key does, and another ("E  FABRICATOR", "E  GET OUT · F  TAKE THEM"): each key drawn as a
  // cap, then what it does. Anything else as it is. Its text is the same either way.
  function keyed(el, line) {
    if (el.dataset.line === line) return;
    el.dataset.line = line;
    const bits = line.split(" · ").flatMap((part, k) => {
      const m = /^([A-Z0-9]{1,5})  (.+)$/.exec(part);
      const key = m && document.createElement("kbd");
      if (m) key.textContent = m[1];
      return [k ? " · " : "", ...(m ? [key, "  " + m[2]] : [part])];
    });
    el.replaceChildren(...bits);
  }

  // Proximity voice's corner: you on the air (or why you can't be), and who's talking near you
  // (`bc_client_core::page::VoiceView`). Nothing when there's nothing to say.
  function renderVoice(vc) {
    const box = $("voice");
    box.classList.toggle("hidden", !vc);
    if (!vc) return;
    const why = {
      asking: "MICROPHONE: ALLOW IT IN YOUR BROWSER",
      denied: "MICROPHONE BLOCKED: ALLOW IT IN YOUR BROWSER'S SITE SETTINGS",
      none: "NO MICROPHONE: YOU HEAR THE PEOPLE NEAR YOU, BUT CAN'T TALK",
      busy: "THE MICROPHONE IS BUSY IN ANOTHER APP",
      unsupported: "THIS BROWSER CAN'T DO VOICE",
      failed: "THE MICROPHONE DIDN'T OPEN",
    };
    const me = vc.onAir ? (vc.radio ? "TRANSMITTING" : "TALKING") : (why[vc.mic] || "");
    const line = $("voice-me");
    line.textContent = me;
    line.classList.toggle("hidden", !me);
    line.classList.toggle("live", !!vc.onAir);
    line.classList.toggle("radio", !!vc.radio);
    $("voice-talking").replaceChildren(...(vc.talking || []).map((name) => {
      const row = document.createElement("div");
      row.textContent = name;
      return row;
    }));
  }

  // --- Reports (F7, or REPORT A BUG on the menu and the controls sheet): a line of what's wrong and
  // its kind, sent with the build, where the pilot is, the frame rate and the link's counts, and
  // the frame they were looking at (the game's own picture of it: crates/bc-client/src/report.rs),
  // to the game server's `bugs` (crates/bc-server/src/bugs.rs) in the document the Elo Pros
  // intake takes too (boot.js, `bcReports`). The page owns the composer, so it works while the
  // game doesn't; the game is only told, so its keys and the pointer stand aside. Nothing in it
  // says who the pilot is: only these fields of window.__bc go, never its sign-in, its wallet or
  // its resume token. ---
  const REPORT_FIELDS = {
    place: ["screen", "panel", "place", "mode", "frame", "camera", "alive", "pos", "speed", "footing",
      "surface_body", "feet", "deck_feet", "town_feet", "town_district", "town_driving", "town_speed",
      "terminal"],
    vitals: ["fps", "frames", "gfx", "gfx_tier", "backend", "town_ms", "town_life_ms", "town_draws",
      "town_tris", "audio_state"],
    net: ["link", "welcomed", "rtt_ms", "snapshots", "max_snapshot", "reconnects", "prediction_error_m",
      "entities", "unresolved_bodies", "last_error"],
  };
  const REPORT_KINDS = ["look", "world", "verb", "net", "numbers", "other"];
  // How long the page waits for the game's picture before sending without one: a few of its frames
  // (the picture is read back a frame or two after it's asked for, and a page drawing in software
  // takes seconds over one), at least two seconds and at most thirty.
  function shotWait() {
    const fps = Number(window.__bc?.fps) || 0;
    return Math.min(30_000, Math.max(2_000, fps > 0 ? 8_000 / fps : 2_000));
  }
  const composer = { open: false, kind: "look", busy: false, shot: Promise.resolve(null) };
  let shotWaiting = null;

  // The game hands its frame over here (report.rs): `w` by `h`, RGBA. The page makes the PNG.
  window.bcReportShot = (w, h, rgba) => {
    const done = shotWaiting;
    shotWaiting = null;
    if (!done) return;
    try {
      const c = document.createElement("canvas");
      c.width = w;
      c.height = h;
      c.getContext("2d").putImageData(new ImageData(new Uint8ClampedArray(rgba), w, h), 0, 0);
      c.toBlob((blob) => {
        if (!blob) return done(null);
        const r = new FileReader();
        r.onload = () => done(String(r.result).split(",")[1] || null);
        r.onerror = () => done(null);
        r.readAsDataURL(blob);
      }, "image/png");
    } catch (_) {
      done(null);
    }
  };

  // The frame as it is now, a base64 PNG; null when there's no world to show (or it took too long).
  function takeShot() {
    if (!ready || view.screen !== "playing") return Promise.resolve(null);
    return new Promise((done) => {
      const finish = (b64) => {
        clearTimeout(timer);
        if (shotWaiting === finish) shotWaiting = null;
        done(b64);
      };
      const timer = setTimeout(() => finish(null), shotWait());
      shotWaiting = finish;
      send("report", { open: composer.open, shot: true });
    });
  }

  // A report of `kind`, in the player's (or an agent's) `words`, with the allowlisted fields.
  function reportDoc(kind, words, runtime) {
    const b = window.__bc || {};
    const doc = window.bcReports.doc(kind, words, words, "", runtime, {
      screen: view.screen,
      panel: view.panel,
      place: view.place || b.place,
    });
    for (const [part, keys] of Object.entries(REPORT_FIELDS)) {
      const o = {};
      for (const k of keys) if (b[k] !== undefined && b[k] !== null && b[k] !== "") o[k] = b[k];
      if (Object.keys(o).length) doc[part] = o;
    }
    doc.machine = window.bcReports.machine();
    doc.errors = window.bcBoot?.errors?.() || [];
    return doc;
  }

  // Files a report, with `shot` (a promise of the frame, or null), and says what the intake said:
  // `{id, fingerprint, seen, shot}`, or throws why not. A picture the intake refuses as too big
  // (bugs.rs's answer, or the Elo Pros intake's 413) is dropped, and the report sent once more
  // without it: the words matter more than the frame.
  async function fileReport(kind, words, runtime, shot) {
    const doc = reportDoc(kind, words, runtime);
    const png = await shot;
    try {
      return await window.bcReports.send(doc, png);
    } catch (e) {
      const tooBig = e.status === 413 || /(screenshot|body) is (too big|over)/i.test(e.message || "");
      if (!png || !tooBig) throw e;
      return window.bcReports.send(doc, null);
    }
  }

  function reportNote(text, bad) {
    const n = $("report-note");
    n.textContent = text;
    n.classList.toggle("error", !!bad);
  }

  function pickKind(kind) {
    composer.kind = REPORT_KINDS.includes(kind) ? kind : "look";
    for (const b of document.querySelectorAll("#report-kinds [data-kind]")) {
      b.setAttribute("aria-checked", String(b.dataset.kind === composer.kind));
    }
  }

  function openReport() {
    if (composer.open) return;
    composer.open = true;
    // The picture first, of the world as it is now; and the game stands aside. The head says
    // once it's taken (`data-shot`: taking, taken or none).
    const box = $("report");
    const shot = takeShot();
    composer.shot = shot;
    box.dataset.shot = "taking";
    $("report-shot").textContent = "";
    shot.then((b64) => {
      if (composer.shot !== shot) return;
      box.dataset.shot = b64 ? "taken" : "none";
      $("report-shot").textContent = b64 ? "A PICTURE OF THE SCREEN GOES WITH IT" : "";
    });
    if (!(ready && view.screen === "playing")) send("report", { open: true });
    pickKind(composer.kind);
    reportNote("");
    show($("report"), true);
    $("report-input").focus();
  }

  function closeReport() {
    if (!composer.open) return;
    composer.open = false;
    show($("report"), false);
    $("report-input").blur();
    send("report", { open: false });
    canvas()?.focus();
  }

  async function sendReport() {
    if (composer.busy) return;
    const words = $("report-input").value.trim();
    if (!words) {
      reportNote("SAY WHAT'S WRONG, IN A FEW WORDS", true);
      return;
    }
    composer.busy = true;
    reportNote("SENDING…");
    try {
      const got = await fileReport(composer.kind, words, "browser", composer.shot);
      // Sent: the words go. A draft that wasn't stays for the next try.
      $("report-input").value = "";
      const many = got.seen > 1 ? ` · ${got.seen} REPORTS OF THIS NOW` : "";
      const bare = $("report").dataset.shot === "taken" && got.shot === false ? " · WITHOUT THE PICTURE (TOO BIG)" : "";
      reportNote(`SENT · ${got.id || "THANK YOU"}${many}${bare}`);
      setTimeout(() => {
        if (!composer.busy) closeReport();
      }, 1400);
    } catch (e) {
      reportNote(`NOT SENT: ${String(e.message || e).toUpperCase()} · YOUR WORDS ARE KEPT`, true);
    } finally {
      composer.busy = false;
    }
  }

  // The gallery's way in: the composer open on `r.kind`, `r.words` typed (null: closed).
  function reportIn(r) {
    if (!r) return closeReport();
    pickKind(r.kind);
    openReport();
    $("report-input").value = r.words || "";
  }

  // For the agents' playtests (`scripts/pt report`): a report as the composer would file it, with
  // the frame, from an agent.
  window.bcReport = {
    open: openReport,
    close: closeReport,
    file: (kind, words) => fileReport(kind, String(words || ""), "agent", takeShot()),
  };

  // --- The game's view. ---
  function update(v) {
    view = v;
    renderRadio(v);
    renderVoice(v.voice);
    const s = v.screen;
    const onTitle = s === "title" || s === "connecting" || s === "failed";
    show($("title"), onTitle);
    // With ?autoplay the title is only the link's state: no choices, no form until something fails.
    $("title").classList.toggle("autoplay", autoplay);
    show($("launch"), !autoplay || s === "failed");
    // While it dials, the form stays where it was, out of reach.
    $("launch").classList.toggle("busy", s === "connecting");
    $("front-nav").classList.toggle("busy", s === "connecting");
    // A dial's state shows under LAUNCH, on PLAY.
    if (s !== "title" && onTitle && pane !== "play") openPane("play");
    const linkBox = s === "connecting" || s === "failed" || (s === "title" && autoplay);
    show($("link"), linkBox);
    const msg = $("link-message");
    msg.classList.toggle("error", s === "failed");
    if (s === "connecting" && v.signing) msg.textContent = SIGNING;
    else if (s === "connecting") msg.textContent = "Dialling the sector…";
    else if (s === "failed") msg.textContent = v.message || "The link is down.";
    else msg.textContent = "";
    show($("reload"), s === "failed" && v.reload);
    show($("cancel"), s === "connecting");
    drawLaunch();

    show($("banner"), s === "reconnecting");
    if (s === "reconnecting") {
      const when = v.retryIn > 0 ? `reconnecting in ${v.retryIn} s` : "reconnecting…";
      $("banner-text").textContent = `LINK LOST · ${when} (attempt ${Math.max(1, v.attempt)})` +
        (v.signing ? `\n${SIGNING}` : v.message ? `\n${v.message}` : "");
    }

    show($("pause"), s === "playing" && v.panel === "pause");
    // Signed in, leaving puts the pilot to sleep in the cockpit: in a hide spot the suit is left
    // hidden (and under survival rules it outlasts a restart), at rest on a body it's parked, in
    // the air in a body's grip it comes down and parks; a guest's suit goes with them. On foot (in
    // the bay, out on Bay Row or in the ring's town) nothing is out.
    const afoot = v.place === "hangar" || v.place === "base" || v.place === "town";
    const hidden = v.signedIn && v.hideSpot && v.survival;
    $("disconnect-button").textContent = v.place === "hangar" ? "LEAVE THE BAY"
      : v.place === "base" ? "LEAVE BAY ROW"
      : v.place === "town" ? "QUIT TO THE TITLE"
      : !v.signedIn ? "DISCONNECT"
      : hidden ? "LEAVE SUIT HIDDEN"
      : v.parkable ? "PARK & DISCONNECT"
      : "SLEEP & DISCONNECT";
    $("pause-where").textContent = v.place === "hangar" ? (v.bayLine || "").split(" · ")[0]
      : v.place === "base" ? "Bay Row, outside your bay"
      : v.place === "town" ? "The ring's town"
      : v.hideSpot ? v.hideSpot
      : "Out in the sector";
    $("pause-runs").textContent = v.place === "town" ? "The town goes on while this is open."
      : afoot ? "The colony goes on while this is open."
      : "The sector goes on while this is open: your suit can be hit.";
    const who = address && !ACCOUNT.test(address) ? `Signed in as ${short(address)}. ` : "Signed in. ";
    if (afoot) {
      $("pause-who").textContent = v.signedIn
        ? who + "Your hangar is kept while you're away: its stores, its suit, its jobs, your orders on the exchange." +
          (v.place === "base" ? " You wake in your bay next time, not out on the row."
            : v.place === "town" ? " You wake here in the town next time, where you left it, and so does what the Watch wants of you." : "")
        : "Playing as a guest: your hangar, and everything in it, is gone when you leave. Connect a wallet to keep it.";
      // (This button isn't the way home from the town: the lift is.)
      if (v.place === "town") $("pause-who").textContent += " The way back up to your bay is a spoke's lift: E at its door.";
    } else {
      $("pause-who").textContent = !v.signedIn
        ? "Flying as a guest: your suit is lost when you leave."
        : who + (v.hideSpot
          ? `Hidden in ${v.hideSpot}: after 8 s (60 s after a fight) it's seen only within 150 m.` +
            (v.survival ? " It survives a server restart." : "")
          : v.parkable
          ? "Your suit stays parked here while you sleep: after 8 s (60 s after a fight) sensors lose it, and eyes see it only within 400 m."
          : v.aloft
          ? "Your suit stays here while you sleep: in the grip, it settles onto the body below and parks where it lands."
          : "Your suit stays out here while you sleep, drifting on as it was. Land on a body, or rest against one, to park it.");
    }
    show($("settings"), v.panel === "settings");
    const hint = $("hint");
    hint.textContent = v.hint || "";
    show(hint, s === "playing" && !!v.hint && v.panel === "none");
    show($("help"), v.help);
    // Opened in the world, the sheet starts at the section for where the pilot is (flying, the
    // hangar's came first and FLIGHT and COMBAT were below the fold).
    if (v.help && !helpWas && s === "playing") {
      const title = v.place === "town" ? "IN THE TOWN"
        : v.place === "hangar" || v.place === "base" ? "IN THE HANGAR"
        : "FLIGHT";
      const h = [...document.querySelectorAll("#controls-list h3")].find((e) => e.textContent === title);
      h?.closest("section")?.scrollIntoView({ block: "start" });
    }
    helpWas = v.help;
    show($("prompt"), s === "playing" && v.clickToFly && !v.help && !v.sequence);
    // On foot a click walks (at the wheel, drives); else it flies.
    const verb = v.driving ? "DRIVE" : afoot ? "WALK" : "FLY";
    $("prompt-main").textContent = v.refused ? `CLICK AGAIN TO ${verb}` : `CLICK TO ${verb}`;

    // Survival rules, on foot (the bay, Bay Row, the town): the bay's line. A dot to aim by (E uses
    // what it's on, the pointer locked or not), but not at the wheel; and what can be used.
    const playing = s === "playing";
    const bayLine = $("bay-line");
    bayLine.textContent = v.bayLine || "";
    // (Under the town's sky, and on the bay's pale walls, the line needs something dark behind it.)
    bayLine.classList.toggle("backed", v.place === "town" || v.place === "hangar");
    show(bayLine, playing && !!v.bayLine && v.panel === "none");
    const radar = playing && !!v.radar && v.panel === "none" && !v.help;
    show($("radar"), radar);
    if (radar) drawRadar(v.radar);
    show($("dot"), playing && v.onFoot && !v.driving && !v.help && v.panel === "none");
    const use = $("use");
    keyed(use, v.prompt || "");
    // (At the wheel it sits low, clear of the car.)
    use.classList.toggle("low", !!v.driving);
    show(use, playing && !!v.prompt && v.panel === "none" && !v.help);
    // A terminal: opened on the tab of the one used; the book stops coming when it closes.
    const termOpen = playing && v.panel === "terminal";
    // Stepped away from: the suit's console opens on what needs doing first again.
    if (!termOpen && !$("terminal").classList.contains("hidden")) suitSlot = "";
    show($("terminal"), termOpen);
    if (termOpen && !terminalShown) {
      terminalShown = true;
      openTab(v.terminal || tab);
    } else if (!termOpen && terminalShown) {
      terminalShown = false;
      paintDraft = null;
      paintPreview(null);
      suitView(false);
      watch("");
      watchBoard(false);
    }
    // A sortie's news.
    $("news").classList.toggle("afoot", !!v.onFoot);
    if (v.newsSeq !== newsSeq) {
      newsSeq = v.newsSeq;
      if (v.news) {
        const n = $("news");
        n.textContent = v.news;
        n.classList.toggle("bad", !!v.newsBad);
        n.classList.toggle("aside", !!v.newsAside);
        show(n, true);
        clearTimeout(newsTimer);
        // (Long enough to read: a long line, such as the arrival's, stays longer.)
        const words = v.news.split(/\s+/).length;
        newsTimer = setTimeout(() => show(n, false), Math.min(12000, Math.max(5000, words * 400)));
      }
    }

    // A sortie's payout sheet: what it earned and cost, for a while under its news.
    if (v.debriefSeq !== debriefSeq) {
      debriefSeq = v.debriefSeq;
      const box = $("debrief");
      if (v.debrief && v.debrief.length) {
        const cr = (n) => `${n > 0 ? "+" : n < 0 ? "−" : ""}${Math.abs(n).toLocaleString("en-US")} CR`;
        const lines = $("debrief-lines");
        lines.replaceChildren(
          ...v.debrief.map(([what, n]) => {
            const row = document.createElement("div");
            const a = document.createElement("span");
            const b = document.createElement("span");
            a.textContent = what;
            b.textContent = cr(n);
            b.className = n >= 0 ? "earned" : "spent";
            row.append(a, b);
            return row;
          }),
        );
        const net = $("debrief-net");
        net.replaceChildren();
        const a = document.createElement("span");
        const b = document.createElement("span");
        a.textContent = "NET";
        b.textContent = cr(v.debriefNet);
        net.append(a, b);
        net.classList.toggle("bad", v.debriefNet < 0);
        show(box, true);
        clearTimeout(debriefTimer);
        debriefTimer = setTimeout(() => show(box, false), 12000);
      } else {
        show(box, false);
      }
    }
    // A panel opened over it puts it away.
    if (v.panel !== "none") show($("debrief"), false);

    if (v.toastSeq !== toastSeq) {
      toastSeq = v.toastSeq;
      // Over a terminal its log says it (the toast would cover its tabs).
      if (v.toast && v.panel !== "terminal") {
        const t = $("toast");
        t.textContent = v.toast;
        show(t, true);
        clearTimeout(toastTimer);
        toastTimer = setTimeout(() => show(t, false), 2500);
      }
    }
  }

  // The town's radar: the blocks round the pilot (the way they face up), the lifts' doors, the
  // Watch's cars after them, and where they're bound, held at the rim when it's further off.
  const RADAR_M = 190;
  function drawRadar(r) {
    const c = $("radar");
    const dpr = window.devicePixelRatio || 1;
    const size = Math.round(168 * dpr);
    if (c.width !== size) { c.width = size; c.height = size; }
    const g = c.getContext("2d");
    const R = size / 2, k = (R - 2 * dpr) / RADAR_M;
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.clearRect(0, 0, size, size);
    g.save();
    g.beginPath();
    g.arc(R, R, R - dpr, 0, Math.PI * 2);
    g.clip();
    g.fillStyle = "rgba(4, 10, 18, 0.72)";
    g.fillRect(0, 0, size, size);
    // The floor from above: x to the right, s up; turned so the way they face is up.
    g.translate(R, R);
    g.rotate(Math.PI + r.yaw);
    const fills = ["rgba(159,198,230,0.30)", "rgba(110,200,140,0.30)", "rgba(159,232,255,0.14)",
      "rgba(255,181,71,0.24)", "rgba(70,170,190,0.45)"];
    for (const [x0, x1, s0, s1, kind] of r.blocks) {
      g.fillStyle = fills[kind] || fills[0];
      g.fillRect(x0 * k, -s1 * k, (x1 - x0) * k, (s1 - s0) * k);
    }
    g.fillStyle = "#9fe8ff";
    for (const [x, s] of r.lifts) g.fillRect(x * k - 3 * dpr, -s * k - 3 * dpr, 6 * dpr, 6 * dpr);
    // Those hailing a ride: amber, a ring round each.
    g.fillStyle = g.strokeStyle = "#ffb547";
    g.lineWidth = dpr;
    for (const [x, s] of r.hailing) {
      g.beginPath();
      g.arc(x * k, -s * k, 2 * dpr, 0, Math.PI * 2);
      g.fill();
      g.beginPath();
      g.arc(x * k, -s * k, 4 * dpr, 0, Math.PI * 2);
      g.stroke();
    }
    // The Watch's: red, blinking.
    if (Math.floor(performance.now() / 300) % 2 === 0 || r.watch.length === 0) g.fillStyle = "#ff5b4f";
    else g.fillStyle = "#ffd0cc";
    for (const [x, s] of r.watch) {
      const far = Math.hypot(x, s), cap = Math.min(1, (RADAR_M - 6) / Math.max(far, 1));
      g.beginPath();
      g.arc(x * cap * k, -s * cap * k, 3.2 * dpr, 0, Math.PI * 2);
      g.fill();
    }
    // Where they're bound: a diamond, at the rim when it's off the radar.
    const [gx, gs] = r.goal;
    const far = Math.hypot(gx, gs), cap = Math.min(1, (RADAR_M - 10) / Math.max(far, 1));
    g.save();
    g.translate(gx * cap * k, -gs * cap * k);
    g.rotate(Math.PI / 4);
    g.fillStyle = r.fare ? "#ffb547" : "#9fe8ff";
    if (far > 6) g.fillRect(-3.5 * dpr, -3.5 * dpr, 7 * dpr, 7 * dpr);
    g.restore();
    g.restore();
    // The pilot: a wedge, nose up.
    g.fillStyle = "#ffffff";
    g.beginPath();
    g.moveTo(R, R - 6 * dpr);
    g.lineTo(R + 4 * dpr, R + 5 * dpr);
    g.lineTo(R - 4 * dpr, R + 5 * dpr);
    g.closePath();
    g.fill();
    g.strokeStyle = "rgba(159, 198, 230, 0.55)";
    g.lineWidth = dpr;
    g.beginPath();
    g.arc(R, R, R - dpr, 0, Math.PI * 2);
    g.stroke();
  }

  function init(data) {
    ready = true;
    frames = data.frames || [];
    autoplay = !!data.autoplay;
    if (data.frame && frames.some((f) => f.slug === data.frame)) chosen = data.frame;
    // The last callsign launched, unless one was typed while the game loaded.
    const callsign = $("callsign");
    if (data.name && !callsign.value) callsign.value = data.name;
    renderFrames();
    renderControls(data.controls || []);
    update(view);
    const idle = !document.activeElement || document.activeElement === document.body || document.activeElement === canvas();
    if (!autoplay && pane === "play" && idle) callsign.focus();
  }

  // --- Settings: built once, then only the values change (so a dragged slider isn't rebuilt
  // under the pointer). ---
  const settingRows = new Map();
  function renderSettings(data) {
    const box = $("settings-list");
    if (!settingRows.size) {
      let group = null;
      let table = null;
      box.append(jumps([...new Set(data.rows.map((r) => r.group))]));
      for (const r of data.rows) {
        if (r.group !== group) {
          group = r.group;
          const section = document.createElement("section");
          const h = document.createElement("h3");
          h.textContent = group;
          table = document.createElement("div");
          table.className = "setting-rows";
          section.append(h, table);
          box.append(section);
        }
        const row = document.createElement("label");
        row.className = "setting";
        const name = document.createElement("span");
        name.textContent = r.label;
        const value = document.createElement("span");
        value.className = "value";
        let input;
        if (r.kind === "range") {
          input = document.createElement("input");
          input.type = "range";
          // The game's numbers are f32s, which come as 0.05000000074505806: a step that long
          // stopped the sliders at 95%.
          const round = (x) => String(Number(Number(x).toPrecision(6)));
          input.min = round(r.min);
          input.max = round(r.max);
          input.step = round(r.step);
          input.addEventListener("input", () => send("set", { key: r.key, value: input.value }));
        } else if (r.kind === "toggle") {
          input = document.createElement("input");
          input.type = "checkbox";
          input.addEventListener("change", () => send("set", { key: r.key, value: String(input.checked) }));
        } else {
          input = document.createElement("select");
          for (const c of r.choices) {
            const o = document.createElement("option");
            o.value = c;
            o.textContent = c.toUpperCase();
            input.append(o);
          }
          input.addEventListener("change", () => send("set", { key: r.key, value: input.value }));
        }
        input.dataset.key = r.key;
        row.append(name, input, value);
        table.append(row);
        settingRows.set(r.key, { input, value, kind: r.kind });
      }
    }
    // The game's field of view is vertical; other games mostly quote the horizontal one, so give
    // both (horizontal at this window's shape).
    const fovText = (v) => {
      const aspect = window.innerWidth / Math.max(1, window.innerHeight);
      const h = (2 * Math.atan(Math.tan((v * Math.PI) / 360) * aspect) * 180) / Math.PI;
      return `${v}° V\n${Math.round(h)}° H`;
    };
    for (const r of data.rows) {
      const row = settingRows.get(r.key);
      if (!row) continue;
      if (row.kind === "range") {
        if (document.activeElement !== row.input) row.input.value = r.value;
        const n = Number(r.value);
        row.value.textContent = r.key === "fov" ? fovText(n) : r.max <= 1 ? `${Math.round(n * 100)}%` : `${n.toFixed(2)}×`;
      } else if (row.kind === "toggle") {
        row.input.checked = r.value === "true";
        row.value.textContent = r.value === "true" ? "ON" : "OFF";
      } else {
        row.input.value = r.value;
        row.value.textContent = "";
      }
    }
  }

  // --- The hangar's terminals (survival rules). The game sends the catalogue once and the pilot's
  // hangar whenever the server's word on it changes (crates/bc-client/src/terminal.rs); what the
  // pilot asks for goes back as {cmd: "hangar", req}, a request the server checks and answers. ---
  let catalogue = { items: [], recipes: [], lines: [], parts: [], systems: [], module_mounts: [], fee_bp: 0, dishes: [], body_full_s: 0, peckish_s: 0 };
  const items = new Map();
  const lines = new Map();
  let hangar = null;
  let tab = "fabricator";
  let terminalShown = false;
  // The kind open in each list; the item watched on the Exchange, and for an order at the pilot's
  // own price (`ownOpen`) its side; the item they came to buy, and the tab they came from.
  let fabFilter = "materials";
  let storesFilter = "goods";
  let exFilter = "goods";
  let boardView = "contracts";
  let watching = "";
  let side = "sell";
  let ownOpen = false;
  let shopping = null;
  // What the pilot is typing, by field (a re-render keeps it).
  const drafts = {};
  const ask = (req) => send("hangar", { req });

  const esc = (t) => String(t ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
  const fmt = (n) => Number(n || 0).toLocaleString("en-US");
  const nameOf = (slug) => items.get(slug)?.name || slug;
  const isBulk = (slug) => !!items.get(slug)?.bulk;
  const amount = (slug, qty) => (isBulk(slug) ? `${fmt(qty)} kg` : fmt(qty));
  const unit = (slug) => (isBulk(slug) ? "CR/t" : "CR");
  const worth = (slug, price, qty) => Math.floor(isBulk(slug) ? (price * qty) / 1000 : price * qty);
  const secs = (s) =>
    s >= 3600 ? `${Math.floor(s / 3600)}h ${Math.floor((s % 3600) / 60)}m` : s >= 60 ? `${Math.floor(s / 60)}m ${s % 60}s` : `${s}s`;
  const partName = (slug) => catalogue.parts.find((p) => p.slug === slug)?.name || slug;
  const stockOf = (slug) => {
    const v = hangar?.view;
    if (!v) return 0;
    const it = items.get(slug);
    if (it?.kind === "part") return v.parts.filter((u) => u.line === it.line && u.part === it.part).length;
    const e = v.stock.find(([i]) => i === slug);
    return e ? e[1] : 0;
  };
  const draft = (key, dflt) => (key in drafts ? drafts[key] : dflt);
  const data = (attrs) => Object.entries(attrs).map(([k, v]) => `data-${k}="${esc(v)}"`).join(" ");
  const button = (label, attrs, cls, off) =>
    `<button type="button" ${cls ? `class="${cls}"` : ""} ${data(attrs)}${off ? " disabled" : ""}>${label}</button>`;
  const input = (key, value, extra) => `<input data-key="${esc(key)}" value="${esc(value)}" ${extra || ""}>`;
  // The number typed in a field (or what it starts at).
  const num = (key, dflt) => Math.max(0, Math.floor(Number(String(draft(key, dflt)).replace(/[,\s]/g, "")) || 0));
  const systemName = (slug) => catalogue.systems.find((x) => x.slug === slug)?.name || slug;
  // What's damaged or failed inside a part, in words.
  const faultWords = (faults) =>
    Object.entries(faults || {}).map(([sys, level]) => `<b class="${level}">${esc(systemName(sys))} ${level}</b>`).join(", ");

  const upper1 = (t) => t.charAt(0).toUpperCase() + t.slice(1);

  // --- A terminal's parts: the chips of its kinds, a list of rows to pick from, and the ticket of
  // the one picked, with the one thing to do in amber (Enter does it). ---
  const chips = (act, list, on) =>
    `<div class="chips">${list.map(([f, label]) => button(label, { act, f }, on === f ? "active" : "")).join("")}</div>`;
  const list = (head, rows, none) =>
    `<div class="list"><table><tr>${head.map(([t, n]) => `<th${n ? ' class="num"' : ""}>${t}</th>`).join("")}</tr>${rows}</table>` +
    `${rows ? "" : `<div class="none">${none || "Nothing here."}</div>`}</div>`;
  const pickRow = (key, cells, on) =>
    `<tr class="pick${on ? " chosen" : ""}" ${data({ act: "pick", item: key })}>${cells.map(([html, cls]) => `<td${cls ? ` class="${cls}"` : ""}>${html}</td>`).join("")}</tr>`;
  const go = (label, attrs, off) => `<button type="button" class="go" ${data(attrs)}${off ? " disabled" : ""}><span>${label}</span>${off ? "" : "<kbd>ENTER</kbd>"}</button>`;
  // How much: the amount (typed over, or a step either way), and all there is (`max`).
  const stepper = (key, slug, n, max, word) => {
    const text = String(draft(key, n));
    const what = word || (isBulk(slug) ? "kg" : n === 1 ? "piece" : "pieces");
    const step = (by) => ({ act: "step", for: key, by, n, item: slug });
    return `<div class="stepper">${button("−", step(-1))}<label>${input(key, text, `inputmode="numeric" style="width:${Math.max(2, text.length) + 0.2}ch"`)}<span>${what}</span></label>${button("+", step(1))}` +
      (max > 0 ? button(`All ${fmt(max)}${word ? "" : ` ${what}`}`, { act: "all", for: key, n: max }, "all") : "") + `</div>`;
  };
  // A step from `n`: in round numbers for what's weighed, by ones for pieces.
  function stepped(slug, n, by) {
    if (!isBulk(slug)) return Math.max(1, n + by);
    const from = by > 0 ? n : n - 1;
    const s = from >= 5000 ? 1000 : from >= 1000 ? 500 : from >= 100 ? 100 : 10;
    return Math.max(1, by > 0 ? (Math.floor(n / s) + 1) * s : (Math.ceil(n / s) - 1) * s);
  }
  // What something takes, a line each, short of it in red; and the one thing to do: it (`act`: a
  // button's label and data), or, short of something the Exchange has, buying that first.
  const needs = (list) =>
    `<div class="needs">${list.map(([slug, q]) => {
      const have = stockOf(slug);
      return `<span>${esc(nameOf(slug))}</span><span class="${have >= q ? "" : "bad"}">${amount(slug, q)} <small>of ${fmt(have)}</small></span>`;
    }).join("")}</div>`;
  function goOrBuy(list, act) {
    const short = list.filter(([slug, q]) => stockOf(slug) < q);
    if (!short.length) return go(act[0], act[1]);
    const [slug, q] = short.find(([s]) => quoteOf(s)?.ask != null) || [];
    return slug ? go(`BUY ${esc(nameOf(slug).toUpperCase())}`, { act: "shop", item: slug, n: q - stockOf(slug) }) : go("NOT ENOUGH IN THE STORES", act[1], true);
  }
  // The row picked in a list (`where`: the tab, and its kind), kept while it's still there.
  const picked = {};
  const pickOf = (where, keys) => (keys.includes(picked[where]) ? picked[where] : keys[0]);
  let pickAt = "";

  function catalogueIn(json) {
    catalogue = JSON.parse(json);
    items.clear();
    for (const it of catalogue.items) items.set(it.slug, it);
    lines.clear();
    for (const l of catalogue.lines) lines.set(l.slug, l);
    if (terminalShown) renderTerminal();
  }

  function hangarIn(json) {
    hangar = JSON.parse(json);
    if (terminalShown) renderTerminal();
  }

  const KINDS = [["goods", "MATERIALS"], ["weapons", "WEAPONS"], ["modules", "EQUIPMENT"], ["kits", "CONSUMABLES"], ["parts", "PARTS"]];
  const kindOf = (slug) => ({ part: "parts", weapon: "weapons", module: "modules", kit: "kits" })[items.get(slug)?.kind] || "goods";
  const quoteOf = (slug) => hangar?.market?.quotes.find((q) => q.item === slug);

  // The fabricator: what can be made (materials, weapons, equipment, each line's parts), what one
  // takes, and the queues.
  function renderFabricator() {
    const kinds = [["materials", "MATERIALS"], ["weapons", "WEAPONS"], ["modules", "EQUIPMENT"], ["kits", "CONSUMABLES"], ...catalogue.lines.map((l) => [l.slug, l.name.toUpperCase()])];
    const shown = catalogue.recipes.filter((r) => {
      const it = items.get(r.output);
      if (!it) return false;
      return { material: "materials", weapon: "weapons", module: "modules", kit: "kits", part: it.line }[it.kind] === fabFilter;
    });
    const batches = (r) => Math.min(...r.inputs.map(([slug, q]) => Math.floor(stockOf(slug) / q)));
    pickAt = `fab.${fabFilter}`;
    const on = pickOf(pickAt, shown.map((r) => r.output));
    let out = chips("fab-filter", kinds, fabFilter);
    let rows = shown.map((r) => {
      const n = batches(r);
      return pickRow(r.output, [[esc(nameOf(r.output))], [n ? fmt(n * r.makes) + (isBulk(r.output) ? " kg" : "") : "–", `num ${n ? "good" : "dim"}`], [secs(r.secs), "num"]], r.output === on);
    }).join("");
    const jobs = hangar?.view?.jobs || [];
    if (jobs.length) {
      const index = {};
      rows += `<tr class="group"><td colspan="3">BEING MADE</td></tr>` + jobs.map((j) => {
        const k = (index[j.station] = (index[j.station] ?? -1) + 1);
        return `<tr><td>${esc(nameOf(j.item))}<small>${j.done} of ${j.batches} done, ${j.station === "foundry" ? "at the zero-G foundry" : "at the fabricator"}</small></td>` +
          `<td class="num">${secs(j.secs_left)}</td><td class="act">${button("CANCEL", { act: "cancel-job", station: j.station, index: k })}</td></tr>`;
      }).join("");
    }
    out += list([["MAKES"], ["YOU CAN MAKE", 1], ["TIME", 1]], rows);
    const r = shown.find((x) => x.output === on);
    if (!r) return out;
    const it = items.get(r.output);
    const key = `batches:${r.output}`;
    const n = Math.max(1, num(key, 1));
    const takes = r.inputs.map(([slug, q]) => [slug, q * n]);
    const fee = (r.fee || 0) * n;
    return out + `<div class="ticket"><div class="tk-name">${esc(it.name)}</div>` +
      `<p class="tk-line">${it.summary ? `${esc(upper1(it.summary))}.${it.part ? ` It fits the ${esc(partName(it.part))}.` : ""} ` : ""}Made at the ${esc(r.station_name.toLowerCase())} in ${secs(r.secs * n)}${fee ? `, for ${fmt(fee)} CR` : ""}.</p>` +
      (it.lodestar ? `<p class="tk-line">Lodestar technology. Its armour is siderium, which only the zero-G foundry can make, and the colony won't trade it.</p>` : "") +
      needs(takes) +
      stepper(key, "", n, batches(r) > 1 ? batches(r) : 0, r.makes > 1 ? `× ${amount(r.output, r.makes)}` : "to make") +
      `<div class="acts">${goOrBuy(takes, ["MAKE IT", { act: "make", item: r.output }])}</div></div>`;
  }

  // The stores: what the bay holds, by kind; what's picked can be fitted, sold or broken up.
  function renderStores() {
    const v = hangar?.view;
    if (!v) return `<div class="list"><div class="none">Waiting for the stores' inventory…</div></div>`;
    const fits = new Set(hangar.console?.fits || []);
    const held = v.stock.filter(([slug, q]) => q > 0 && kindOf(slug) === storesFilter);
    const parts = storesFilter === "parts" ? [...v.parts].sort((a, b) => (a.line + a.part).localeCompare(b.line + b.part) || b.condition - a.condition) : [];
    const rows = parts.length
      ? parts.map((u, k) => [`part.${u.line}.${u.part}#${k}`, `${u.condition}%`, u])
      : held.map(([slug, q]) => [slug, amount(slug, q)]);
    pickAt = `stores.${storesFilter}`;
    const on = pickOf(pickAt, rows.map((r) => r[0]));
    const slugOf = (key) => key.split("#")[0];
    let out = chips("stores-filter", KINDS, storesFilter) +
      list([["IN THE STORES"], [storesFilter === "parts" ? "ARMOUR" : "YOU HOLD", 1], ["SELLS FOR", 1]], rows.map(([key, what, unit_]) => {
        const slug = slugOf(key);
        const bid = quoteOf(slug)?.bid;
        const faults = unit_ ? faultWords(unit_.faults) : "";
        return pickRow(key, [[`${esc(nameOf(slug))}${faults ? `<small>${faults}</small>` : ""}`], [what, "num"], [bid != null ? `${fmt(bid)} ${unit(slug)}` : "–", "num dim"]], key === on);
      }).join(""), "None in the stores.");
    if (!on) return out;
    const slug = slugOf(on);
    const it = items.get(slug);
    const u = rows.find((r) => r[0] === on)[2];
    const fit = fits.has(slug);
    const sell = { act: "sell", item: slug };
    const line = u ? `Its armour is at ${u.condition}%.${Object.keys(u.faults || {}).length ? ` Inside: ${faultWords(u.faults)}.` : ""}`
      : it?.kind === "kit" ? `${esc(upper1(it.summary))}. The suit takes up to 3 of each at launch (keys 1 to 4 in flight), and what's left comes home.`
      : it?.summary ? `${esc(upper1(it.summary))}.${it.part ? ` It fits the ${esc(partName(it.part))}.` : ""}`
      : `You hold ${amount(slug, stockOf(slug))}.`;
    return out + `<div class="ticket"><div class="tk-name">${esc(nameOf(slug))}</div><p class="tk-line">${line}</p><div class="acts">` +
      (fit ? go("FIT IT TO THE SUIT", { act: "fit", item: slug }) + button("SELL ON EXCHANGE", sell, "alt") : go("SELL ON EXCHANGE", sell)) +
      (["part", "weapon", "module"].includes(it?.kind) ? button("BREAK IT UP FOR MATERIALS", { act: "scrap", item: slug }, "bare") : "") + `</div></div>`;
  }

  // --- The suit's console: on the suit itself (docs/UI.md, "The suit's console"). The game swings
  // the camera round it in its gantry (`suit_view`: drag to turn, the wheel to come nearer) and says
  // where each of its parts is on the screen (`bcUi.marks`); each part has a tag with a line to it,
  // and the one chosen opens into a card: what's on the part, each with what it would change (the
  // console's `refit`: the stat sheet with each thing on, or without it), and the one thing to do.
  // What isn't a part is at the right's foot, and the suit's plate under its feet. ---
  const SUIT_SLOTS = [
    { id: "head", label: "HEAD", part: "head", side: "l" },
    { id: "arm_r", label: "R ARM", part: "arm_r", side: "l" },
    { id: "legs", label: "LEGS", part: "legs", side: "l" },
    { id: "backpack", label: "PACK", part: "backpack", side: "r" },
    { id: "torso", label: "TORSO", part: "torso", side: "r" },
    { id: "arm_l", label: "L ARM", part: "arm_l", side: "r" },
    { id: "equipment", label: "EQUIPMENT" },
    { id: "paint", label: "PAINT" },
    { id: "service", label: "FUEL AND SERVICE" },
  ];
  const slotKey = (k) => String(k + 1);
  // The stat sheet's rows: the field, its label, how it reads, its bar's full scale, and whether
  // less is better.
  const SUIT_STATS = [
    ["mass_kg", "MASS", (x) => `${(x / 1000).toFixed(2)} t`, 16000, true],
    ["delta_v", "DELTA-V", (x) => `${fmt(Math.round(x))} m/s`, 5000],
    ["accel_g", "ACCEL", (x) => `${x.toFixed(2)} g`, 10],
    ["boost_g", "BOOSTING", (x) => `${x.toFixed(2)} g`, 14],
    ["boost_s", "BOOST", (x) => `${Math.round(x)} s`, 120],
    ["armour", "DAMAGE TAKEN", (x) => `×${x.toFixed(2)}`, 1.2, true],
    ["energy", "ENERGY", (x) => fmt(Math.round(x)), 300],
    ["regen", "REGEN", (x) => `${x.toFixed(1)}/s`, 30],
    ["heat", "HEAT SHED", (x) => `${x.toFixed(1)}/s`, 30],
    ["sensor_m", "SENSORS", (x) => `${(x / 1000).toFixed(1)} km`, 12000],
    ["signature", "SIGNATURE", (x) => `×${x.toFixed(2)}`, 2, true],
    ["hold_kg", "HOLD", (x) => `${fmt(x)} kg`, 6000],
    ["tank_kg", "TANK", (x) => `${fmt(x)} kg`, 6000],
    ["ion_g", "ION DRIVE", (x) => `${x.toFixed(2)} g`, 0.5],
    ["g_tolerance", "PILOT BEARS", (x) => `${x.toFixed(1)} g`, 12],
  ];
  // The open slot ("" until the console first shows a suit: then the first that needs work), the
  // card chosen in each (by slot, and by mount for the equipment), the equipment mount open, and
  // the view of the suit the page has asked the game for.
  let suitSlot = "";
  const suitPick = {};
  let suitMount = -1;
  const suitCam = { yaw: 0.3, zoom: 1 };
  let suitViewOn = false;
  function suitView(on) {
    if (on === suitViewOn) return;
    suitViewOn = on;
    send("suit_view", { on, yaw: suitCam.yaw, zoom: suitCam.zoom });
  }
  const pct100 = (p) => Math.max(0, Math.min(100, p));
  const health = (c) => (c < 35 ? "bad" : c < 75 ? "worn" : "");
  const costLine = (cost) => (cost || []).map(([s, q]) => `${amount(s, q)} ${esc(nameOf(s))}`).join(", ");
  // What `then` changes of `now`: a row per stat that moves, mass first, then the biggest moves.
  function statRows(now, then, limit) {
    if (!now || !then) return [];
    const rows = [];
    for (const [k, label, read, full, less] of SUIT_STATS) {
      const a = now[k] ?? 0;
      const b = then[k] ?? 0;
      const rel = Math.abs(b - a) / Math.max(Math.abs(a), Math.abs(b), 1e-6);
      if (rel < 0.004) continue;
      const d = b - a;
      const sign = d > 0 ? "+" : "−";
      const delta = k === "armour" || k === "signature" ? `${sign}${Math.abs(d).toFixed(2)}` : k === "mass_kg" ? `${sign}${(Math.abs(d) / 1000).toFixed(2)} t` : `${sign}${read(Math.abs(d)).replace(/^×/, "")}`;
      rows.push({ k, label, text: read(b), pct: (100 * b) / full, was: (100 * a) / full, delta, good: d > 0 !== !!less, rel });
    }
    rows.sort((x, y) => (y.k === "mass_kg") - (x.k === "mass_kg") || y.rel - x.rel);
    return limit ? rows.slice(0, limit) : rows;
  }
  // The paint: the suit's livery as it stands, and each part of it chosen from the swatches. What's
  // chosen is a draft (drawn on the suit in the gantry, `paint_preview`) until PAINT pays for it.
  // Swatches that come with a cosmetic on Elo Pros can be tried on the suit; painting them needs
  // the wallet to hold it (the server's read as they signed in).
  const PAINT_CHANNELS = [
    ["body", "Body", "paints"],
    ["trim", "Trim", "paints"],
    ["accent", "Accent", "paints"],
    ["eye", "Sensors", "eyes"],
    ["decal", "Decal", "decals"],
  ];
  let paintDraft = null;
  let paintShown = "";
  const swatchOf = (list, slug) => (catalogue[list] || []).find((s) => s.slug === slug);
  const cosmeticName = (key) => (catalogue.cosmetics || []).find((c) => c.key === key)?.name || key;
  // What going from the paint as it stands to the draft costs (the server's own sum, `livery::Paint::cost_to`).
  function paintCost(cur, want) {
    const cr = catalogue.paint_cr || {};
    let n = 0;
    for (const [ch] of PAINT_CHANNELS) {
      if (ch === "decal") n += want.decal !== "none" && want.decal !== cur.decal ? cr.decal || 0 : 0;
      else n += want[ch] !== cur[ch] ? cr[ch] || 0 : 0;
    }
    return n;
  }
  // The first cosmetic the draft needs that the wallet doesn't hold.
  function paintLacks(want, owned) {
    for (const [ch, , list] of PAINT_CHANNELS) {
      const needs = swatchOf(list, want[ch])?.needs;
      if (needs && !owned.includes(needs)) return needs;
    }
    return null;
  }
  const chip = (list, slug) => {
    const s = swatchOf(list, slug);
    if (list === "decals") return `<span class="chip decal">${esc(s ? s.name.toUpperCase() : "NONE")}</span>`;
    return `<span class="chip" style="--c:${esc(s?.hex || "#000")}"></span>${esc((s?.name || slug).toUpperCase())}`;
  };
  // The page asks the game to draw the draft on the suit while the paint slot is open.
  function paintPreview(want) {
    const json = want ? JSON.stringify(want) : "";
    if (json === paintShown) return;
    paintShown = json;
    send("paint_preview", want ? { paint: want } : {});
  }
  function paintCards(suit, con) {
    const p = con.paint;
    if (!p) return [];
    const cur = p.now;
    const want = paintDraft || cur;
    const owned = p.owned || [];
    const cost = paintCost(cur, want);
    const lacks = paintLacks(want, owned);
    const changed = PAINT_CHANNELS.some(([ch]) => want[ch] !== cur[ch]);
    const credits = hangar?.view?.credits || 0;
    const act = !changed
      ? null
      : lacks
        ? null
        : cost > credits
          ? null
          : [`PAINT IT FOR ${fmt(cost)} CR`, { act: "paint" }];
    const notes = [];
    if (lacks) notes.push(`${esc(cosmeticName(lacks))} isn't in your wallet. It's on Elo Pros: try it on here, and paint it once it's yours.`);
    else if (changed && cost > credits) notes.push(`That paint costs ${fmt(cost)} CR, and you have ${fmt(credits)} CR.`);
    const others = changed ? [button("LEAVE IT AS IT IS", { act: "paint-reset" }, "alt")] : [];
    const cards = PAINT_CHANNELS.map(([ch, label, list]) => {
      const options = catalogue[list] || [];
      const none = ch === "decal" ? [{ slug: "none", name: "None" }] : [];
      const grid = none.concat(options).map((s) => {
        const locked = s.needs && !owned.includes(s.needs);
        const swatch = list === "decals" ? `<span class="sw-name">${esc(s.name.toUpperCase())}</span>` : "";
        const title = locked ? `${s.name}: comes with ${cosmeticName(s.needs)} on Elo Pros` : s.name;
        return `<button type="button" class="sw${want[ch] === s.slug ? " on" : ""}${locked ? " locked" : ""}${list === "decals" ? " dec" : ""}" style="--c:${esc(s.hex || "transparent")}" title="${esc(title)}" data-act="paint-pick" data-ch="${ch}" data-slug="${esc(s.slug)}">${swatch}</button>`;
      }).join("");
      const moved = want[ch] !== cur[ch];
      const price = (catalogue.paint_cr || {})[ch] || 0;
      return {
        key: `paint.${ch}`,
        title: label,
        plate: chip(list, want[ch]),
        plateCls: moved ? "warn" : "",
        rows: [],
        pick: `<div class="swatches">${grid}</div>`,
        about: ch === "decal"
          ? `On the right shoulder, for everyone to see. ${fmt(price)} CR to put one on; taking it off is free.`
          : `${fmt(price)} CR to change. Paint changes how the suit looks and nothing else.`,
        act,
        others,
        notes,
      };
    });
    const isFactory = PAINT_CHANNELS.every(([ch]) => want[ch] === (ch === "decal" ? "none" : p.factory[ch]));
    cards.push({
      key: "paint.factory",
      title: "The frame's own",
      plate: ["body", "trim", "accent"].map((ch) => `<span class="chip" style="--c:${esc(swatchOf("paints", p.factory[ch])?.hex || "#000")}"></span>`).join(""),
      rows: [],
      about: "Its frame's livery in your side's colours, as it left the line. Painting it back is paid for like any other paint.",
      act: isFactory ? act : ["CHOOSE THE FRAME'S OWN", { act: "paint-factory" }],
      others,
      notes: isFactory ? notes : [],
    });
    return cards;
  }

  // The cards for a slot, each: its key, name, plate (and the plate's look), a line under the name,
  // its rows, the stat sheet it would leave (`then`), what it is (`about`), the one thing to do
  // (`act`: a button's label, its data and class), others, notes, and how much it needs doing
  // (`todo`: 2 first). (The paint's also have `pick`, the swatches to choose from.)
  function suitCards(slot, suit, con, line) {
    if (slot.id === "paint") return paintCards(suit, con);
    const st = con.stats;
    const refit = con.refit || {};
    const fits = new Set(con.fits || []);
    const shop = (item, n) => (quoteOf(item)?.ask != null ? [button("BUY ONE ON THE EXCHANGE", { act: "shop", item, n: n || 1 }, "alt")] : []);
    if (slot.part) {
      const p = slot.part;
      const c = suit.parts[catalogue.parts.findIndex((x) => x.slug === p)];
      const r = refit[`part.${p}`] || {};
      const item = `part.${suit.line}.${p}`;
      const spare = (con.spares || {})[p];
      const inside = catalogue.systems.filter((x) => x.part === p);
      const broken = (con.overhauls || []).filter((o) => o.part === p);
      const rep = (con.repairs || []).find((x) => x.part === p);
      const cards = [];
      const name = partName(p);
      if (c != null) {
        if (broken.length) {
          const failed = broken.some((o) => o.level === "failed");
          const takes = [];
          for (const [slug, q] of broken.flatMap((o) => o.cost)) {
            const at = takes.find((x) => x[0] === slug);
            if (at) at[1] += q;
            else takes.push([slug, q]);
          }
          cards.push({
            key: "systems",
            title: broken.length === 1 ? esc(upper1(systemName(broken[0].system))) : "Its systems",
            plate: failed ? "FAILED" : "DAMAGED",
            plateCls: failed ? "bad" : "warn",
            rows: [],
            about: broken.length === 1 ? "To put right, from your stores:" : `${broken.map((o) => `${esc(upper1(systemName(o.system)))} <b class="${o.level}">${o.level}</b>`).join(", ")}. To put right, from your stores:`,
            takes,
            act: broken.length === 1 ? ["MEND IT", { act: "overhaul", part: p }] : ["MEND THEM", { act: "overhaul", part: p }],
            todo: failed ? 2 : 1,
          });
        }
        cards.push({
          key: "fitted",
          title: "Its armour",
          plate: `${c}%`,
          plateCls: health(c) === "bad" ? "bad" : "",
          rows: [],
          about: `${inside.length ? `It covers the ${inside.map((x) => esc(x.name)).join(", ").toLowerCase()}. ` : ""}${rep ? "Back to 100%, from your stores:" : "As good as new."}`,
          takes: rep?.cost,
          act: rep ? ["MEND IT", { act: "repair", part: p }] : null,
        });
      } else {
        cards.push({
          key: "fitted",
          title: `The ${name}`,
          plate: "NOT FITTED",
          plateCls: "bad",
          rows: [],
          about: `Gone with it: ${inside.map((x) => esc(x.name)).join(", ").toLowerCase() || "nothing inside"}.`,
          act: fits.has(item) ? ["FIT ONE FROM THE STORES", { act: "fit", item }] : null,
          others: fits.has(item) ? [] : shop(item),
          notes: fits.has(item) ? [] : [`${con.mend ? "The crew put it back with the rest (M). " : ""}There's none in your stores: make one at the fabricator, or buy one.`],
          todo: 3,
        });
      }
      if (spare) {
        const better = c == null || spare.best > c;
        const then = (r.with || {})[item];
        cards.push({
          key: "spare",
          title: `A spare ${name}`,
          plate: `${spare.best}%`,
          rows: [{ label: "ARMOUR", pct: spare.best, text: `${spare.best}%`, cls: health(spare.best), was: c, delta: c != null && spare.best !== c ? `${spare.best > c ? "+" : "−"}${Math.abs(spare.best - c)}%` : "", good: better }].concat(statRows(st, then, 2)),
          then,
          about: `${spare.count === 1 ? "It's" : `${spare.count} are`} in your stores. ${c == null ? "" : better ? "The one fitted goes back there." : "The one fitted is in better shape."}`,
          act: c == null ? (fits.has(item) ? ["FIT IT", { act: "fit", item }] : null) : better ? ["SWAP IT IN", { act: "swap", kind: "part", part: p, item }] : null,
        });
      }
      // What hangs on it: a weapon, with what fires it.
      const all = catalogue.lines.flatMap((l) => l.mounts.filter(Boolean));
      const most = (f) => Math.max(1, ...all.map((m) => m[f] || 0));
      (line?.mounts || []).forEach((m, k) => {
        if (!m || m.part !== p) return;
        const on = suit.mounts[k];
        const w = refit[`mount.${k}`] || {};
        const have = fits.has(m.weapon);
        const rows = [
          { label: "DAMAGE", pct: (100 * m.damage_s) / most("damage_s"), text: `${fmt(m.damage_s)}/s` },
          { label: "RANGE", pct: (100 * Math.log10(1 + m.range)) / Math.log10(1 + most("range")), text: m.range >= 1000 ? `${(m.range / 1000).toFixed(1)} km` : `${fmt(m.range)} m` },
          { label: "HEAT", pct: (100 * m.heat_s) / most("heat_s"), text: `${m.heat_s}/s` },
        ];
        if (m.rounds && on) rows.push({ label: "ROUNDS", pct: (100 * suit.ammo[k]) / m.rounds, text: fmt(suit.ammo[k]) });
        cards.unshift({
          key: `mount.${k}`,
          title: `${esc(m.name)}`,
          cap: m.key,
          plate: on ? "FITTED" : "NOT FITTED",
          plateCls: on ? "" : "bad",
          rows,
          then: on ? null : (w.with || {})[m.weapon],
          about: on ? m.rounds ? `${fmt(m.rounds)} rounds a load, topped up from the stores at launch.` : m.energy_s ? `It draws ${m.energy_s} energy a second as it fires.` : "" : have ? "It's in your stores." : "There's none in your stores: make one at the fabricator, or buy one.",
          act: on ? null : have ? ["FIT IT", { act: "fit", item: m.weapon }] : null,
          others: on ? [button("TAKE IT OFF", { act: "strip-mount", mount: k }, "alt")] : have ? [] : shop(m.weapon),
          todo: on ? 0 : have ? 2 : 1,
        });
      });
      if (p === "torso" && line?.special) {
        const [what, ...how] = line.special.split(":");
        cards.push({ key: "special", title: esc(what), cap: "H", plate: "", rows: [], about: esc(how.join(":").trim()) });
      }
      if (c != null) {
        const then = r.without;
        cards.push({
          key: "without",
          title: `Without the ${name}`,
          plate: "",
          rows: statRows(st, then, 3),
          then,
          about: p === "torso" ? "The torso is the cockpit and the reactor: it comes off last, and leaves the gantry empty." : "It goes into the stores, and whatever hangs on it with it.",
          others: [button("TAKE IT OFF", { act: "strip-part", part: p }, "alt")],
        });
      }
      return cards.sort((a, b) => (b.todo || 0) - (a.todo || 0));
    }
    if (slot.id === "equipment") {
      const k = suitMount;
      const part = (catalogue.module_mounts || [])[k];
      const kind = (suit.modules || [])[k];
      const r = refit[`module.${k}`] || {};
      const partOn = suit.parts[catalogue.parts.findIndex((x) => x.slug === part)] != null;
      const cards = [];
      if (kind) {
        const slug = `module.${kind}`;
        cards.push({
          key: slug,
          title: esc(nameOf(slug)),
          plate: "FITTED",
          about: `${esc(upper1(items.get(slug)?.summary || ""))}.`,
          rows: statRows(r.without, st, 3),
          others: [button("TAKE IT OFF", { act: "strip-module", module: k }, "alt")],
        });
      }
      const held = Object.entries(r.with || {});
      for (const [slug, then] of held) {
        cards.push({
          key: slug,
          title: esc(nameOf(slug)),
          plate: "IN THE STORES",
          rows: statRows(st, then, 3),
          then,
          about: `${esc(upper1(items.get(slug)?.summary || ""))}.${kind ? ` It would take the ${esc(nameOf(`module.${kind}`))}'s place.` : ""}`,
          act: kind ? ["SWAP IT IN", { act: "swap", kind: "module", module: k, item: slug }] : ["FIT IT", { act: "fit", item: slug }],
        });
      }
      if (!cards.length) {
        cards.push({
          key: "empty",
          title: "Nothing fitted",
          plate: "",
          rows: [],
          about: partOn ? `Nothing in your stores goes on the ${esc(partName(part))}. Equipment comes from the fabricator or the Exchange, one of each kind to a suit.` : `This one is on the ${esc(partName(part))}, and there's no ${esc(partName(part))}: fit that first.`,
          others: partOn ? [button("SEE WHAT'S FOR SALE", { act: "shop", item: "", kind: "modules" }, "alt")] : [],
        });
      }
      return cards;
    }
    // The service: the propellant, the workshop, wear, every number, and taking it all apart.
    const tank = st?.tank_kg || line?.tank || 0;
    const grades = con.grades || [];
    const flying = grades.find((g) => g.grade === (con.grade || "standard")) || grades[0];
    const low = suit.propellant < tank / 2;
    const cards = grades.map((g) => {
      const mine = g === flying;
      const full = (100 * suit.propellant) / Math.max(1, tank);
      const rows = mine ? [{ label: "IN THE TANK", pct: full, text: `${fmt(suit.propellant)} kg`, cls: health(full) }] : [];
      for (const [k, label, read, scale] of SUIT_STATS.filter(([k]) => k === "delta_v" || k === "boost_s")) {
        const d = g[k] - (flying?.[k] ?? g[k]);
        rows.push({ label, pct: (100 * g[k]) / scale, was: mine ? null : (100 * flying[k]) / scale, text: read(g[k]), delta: Math.abs(d) > 0.5 ? `${d > 0 ? "+" : "−"}${read(Math.abs(d))}` : "", good: d > 0 });
      }
      return {
        key: `grade.${g.grade}`,
        title: `${esc(g.name)} propellant`,
        plate: mine ? "IN THE TANK" : g.stores > 0 ? "IN THE STORES" : "NONE HELD",
        rows,
        about: `${fmt(g.stores)} kg in the stores.${mine ? "" : " A purer grade goes further on the same tank. What's in it is pumped back to the stores."}`,
        act: g.stores > 0 && (!mine || suit.propellant < tank) ? [mine ? "FILL THE TANK" : "FUEL WITH IT", { act: "fuel", grade: g.grade }] : null,
        others: g.stores > 0 || (mine && suit.propellant >= tank) ? [] : [button("BUY SOME", { act: "shop", item: g.item, n: Math.max(1, mine ? tank - suit.propellant : tank) }, "alt")],
        todo: mine && low ? 2 : 0,
      };
    });
    const repairs = con.repairs || [];
    const overhauls = con.overhauls || [];
    const wear = con.wear || [];
    const due = wear.some((w) => w.used * 100 >= (con.service_from_pct || 100));
    const work = repairs.length + overhauls.length;
    cards.push({
      key: "workshop",
      title: "The workshop",
      plate: work ? `${work} TO MEND` : "ALL SOUND",
      plateCls: work ? "warn" : "",
      rows: catalogue.parts.map((p, k) => suit.parts[k] != null && { label: p.name.toUpperCase(), pct: suit.parts[k], text: `${suit.parts[k]}%`, cls: health(suit.parts[k]) }).filter(Boolean),
      about: work ? "From your stores:" : "",
      act: repairs.length ? ["MEND ALL ITS ARMOUR", { act: "repair", part: "" }] : overhauls.length || due ? ["MEND ALL ITS SYSTEMS", { act: "overhaul", part: "" }] : null,
      others: repairs.length && (overhauls.length || due) ? [button("MEND ALL ITS SYSTEMS", { act: "overhaul", part: "" }, "alt")] : [],
      notes: repairs.map((x) => `${esc(partName(x.part))}: ${costLine(x.cost)}`).concat(overhauls.map((o) => `${esc(systemName(o.system))}: ${costLine(o.cost)}`)),
    });
    cards.push({
      key: "wear",
      title: "Service life",
      plate: due ? "DUE" : wear.length ? `${wear.length} WORN` : "AS NEW",
      plateCls: due ? "warn" : "",
      rows: wear.map((w) => {
        const used = Math.min(100, Math.round(w.used * 100));
        return { label: systemName(w.system).toUpperCase(), pct: used, text: `${used}%`, cls: used >= 75 ? "bad" : used >= 40 ? "worn" : "" };
      }),
      about: `Flying hours, rounds fired and overheats wear its systems down: at 100% one comes home a level worse. From ${con.service_from_pct}% it can be serviced (${costLine(con.service_cost)} each), and its life starts again.`,
      act: due ? ["SERVICE WHAT'S DUE", { act: "overhaul", part: "" }] : null,
    });
    cards.push({
      key: "sheet",
      title: "Every number",
      plate: "",
      rows: [],
      sheet: SUIT_STATS.filter(([k]) => (st?.[k] ?? 0) !== 0),
    });
    cards.push({
      key: "dismantle",
      title: "Take it all apart",
      plate: "",
      rows: [],
      about: "The suit stripped bare, torso and all, into the stores: the gantry stands empty until a torso goes on again.",
      others: [button("TAKE IT ALL APART", { act: "dismantle" }, "alt danger")],
    });
    return cards;
  }

  // What needs doing in a slot: "bad" (missing, failed, or what stops a launch), "warn" (worn,
  // damaged, not loaded), or "".
  function suitSlotState(slot, suit, con, line) {
    if (slot.part) {
      const c = suit.parts[catalogue.parts.findIndex((x) => x.slug === slot.part)];
      const faults = (con.overhauls || []).filter((o) => o.part === slot.part);
      if (c == null || faults.some((o) => o.level === "failed")) return "bad";
      // (One missing with its weapon in the stores is the first thing to do: the console opens on it.)
      const off = (line?.mounts || []).filter((m, k) => m && m.part === slot.part && !suit.mounts[k]);
      if (off.some((m) => (con.fits || []).includes(m.weapon))) return "bad";
      return off.length || faults.length || c < 50 ? "warn" : "";
    }
    if (slot.id === "service") {
      const tank = con.stats?.tank_kg || line?.tank || 1;
      return suit.propellant < tank / 4 ? "bad" : suit.propellant < tank / 2 ? "warn" : "";
    }
    return "";
  }

  // A part's tag: its name and armour, and under them what's wrong inside it and what hangs on it.
  function suitTag(slot, state, suit, con, line) {
    const c = suit.parts[catalogue.parts.findIndex((x) => x.slug === slot.part)];
    const more = [];
    for (const o of (con.overhauls || []).filter((x) => x.part === slot.part)) more.push(`<span class="w ${o.level === "failed" ? "bad" : "warn"}">${esc(upper1(systemName(o.system)))} ${o.level}</span>`);
    (line?.mounts || []).forEach((m, k) => {
      if (m && m.part === slot.part && c != null) more.push(suit.mounts[k] ? `<span class="w">${esc(m.name)}${m.rounds ? `, ${fmt(suit.ammo[k])} rounds` : ""}</span>` : `<span class="w bad">${esc(m.name)} not fitted</span>`);
    });
    const v = c == null ? `<span class="v bad">GONE</span>` : `<span class="v ${{ bad: "bad", worn: c < 50 ? "warn" : "" }[health(c)] || ""}">${c}%</span>`;
    return `<button type="button" class="tag${slot.id === suitSlot ? " active" : ""}" data-act="refit-slot" data-slot="${slot.id}" data-state="${state}"><span class="n">${slotKey(SUIT_SLOTS.indexOf(slot))} ${slot.label}</span>${v}${more.join("")}</button>`;
  }

  // A row of a card as a tile: its name, the number, its bar (a mark where it was), what it changes.
  function tile(r) {
    const [, n, u] = /^(×?[\d.,]+)(.*)$/.exec(r.text) || [null, r.text, ""];
    return `<div class="tile"><span class="lbl">${esc(r.label)}</span><b>${esc(n)}<small>${esc(u)}</small></b>` +
      `<div class="gauge ${r.cls || ""}"><i style="width:${pct100(r.pct)}%"></i>${r.was != null ? `<u style="left:${pct100(r.was)}%"></u>` : ""}</div>` +
      (r.delta ? `<span class="d ${r.good ? "up" : "down"}">${esc(r.delta)}</span>` : "") + `</div>`;
  }
  function suitCard(c, on) {
    const head = `<div class="rc-head"><span>${c.title}</span>${c.cap ? `<kbd>${esc(c.cap)}</kbd>` : ""}<span class="plate ${c.plateCls || ""}">${c.plate}</span></div>`;
    if (!on) return `<div class="rc" data-act="refit-pick" data-key="${esc(c.key)}">${head}</div>`;
    const acts = (c.act ? goOrBuy(c.takes || [], c.act) : "") + (c.others || []).join("");
    return `<div class="rc chosen" data-key="${esc(c.key)}">${head}<div class="rc-in">` +
      (c.about ? `<p class="tk-line">${c.about}</p>` : "") + (c.pick || "") +
      (c.rows.length ? `<div class="tiles">${c.rows.map(tile).join("")}</div>` : c.then ? `<p class="tk-line">It changes none of the suit's numbers.</p>` : "") +
      (c.sheet ? `<div class="lines">${c.sheet.map(([k, label, read]) => `<span class="lbl">${label}</span><span>${esc(read(hangar.console.stats[k]))}</span><span></span>`).join("")}</div>` : "") +
      (c.takes ? needs(c.takes) : "") + (c.notes || []).map((n) => `<p class="tk-line">${n}</p>`).join("") +
      (acts ? `<div class="acts">${acts}</div>` : "") + `</div></div>`;
  }

  function renderSuit() {
    const v = hangar?.view;
    if (!v) return `<div class="list"><div class="none">Waiting for the bay…</div></div>`;
    const con = hangar.console || {};
    const bay = v.bay;
    // A new suit opens on what needs work again.
    if (bay.state !== "docked") suitSlot = "";
    if (bay.state === "out") {
      return `<div class="list"><div class="none"><p class="tk-line">Your ${esc(lines.get(bay.suit.line)?.name)} is out in the sector. Bring it home: at rest inside the dock's ring of lights, press Enter.</p></div></div>`;
    }
    if (bay.state === "empty") {
      const torsos = con.fits || [];
      pickAt = "torso";
      const on = pickOf(pickAt, torsos);
      return list([["THE GANTRY IS EMPTY"], ["YOU HOLD", 1]], torsos.map((slug) => pickRow(slug, [[esc(nameOf(slug))], [fmt(stockOf(slug)), "num"]], slug === on)).join(""), "A suit starts with its torso, and there's none in your stores: make one at the fabricator, or buy one on the Exchange.") +
        (on ? `<div class="ticket"><div class="tk-name">${esc(nameOf(on))}</div><p class="tk-line">A suit starts with its torso: the cockpit, and the reactor. Put it in the gantry, and the rest goes on it.</p><div class="acts">${go("START A SUIT", { act: "fit", item: on })}</div></div>` : "");
    }
    const suit = bay.suit;
    const line = lines.get(suit.line);
    const states = SUIT_SLOTS.map((s) => suitSlotState(s, suit, con, line));
    if (!SUIT_SLOTS.some((s) => s.id === suitSlot)) {
      suitSlot = SUIT_SLOTS[states.includes("bad") ? states.indexOf("bad") : Math.max(0, states.indexOf("warn"))].id;
    }
    const slot = SUIT_SLOTS.find((s) => s.id === suitSlot);
    // A draft the server has painted is the paint as it stands: nothing left to try on.
    const nowPaint = con.paint?.now;
    if (paintDraft && nowPaint && Object.keys(paintDraft).every((k) => paintDraft[k] === nowPaint[k])) paintDraft = null;
    paintPreview(slot.id === "paint" ? paintDraft : null);
    const mounts = catalogue.module_mounts || [];
    if (suitMount < 0 || suitMount >= mounts.length) {
      // The first mount with something in the stores for it, else the first free one on a part
      // that's there, else the first.
      const offered = mounts.findIndex((p, k) => Object.keys(con.refit?.[`module.${k}`]?.with || {}).length);
      const free = mounts.findIndex((p, k) => !(suit.modules || [])[k] && suit.parts[catalogue.parts.findIndex((x) => x.slug === p)] != null);
      suitMount = offered >= 0 ? offered : Math.max(0, free);
    }
    const cards = suitCards(slot, suit, con, line);
    const pickKey = suitPickKey();
    const chosen = cards.find((c) => c.key === suitPick[pickKey]) || cards[0];
    suitPick[pickKey] = chosen?.key;

    const body = `<div class="rcs">${cards.map((c) => suitCard(c, c === chosen)).join("")}</div>`;
    const side = (s) => SUIT_SLOTS.map((x, k) => {
      if (x.side !== s) return "";
      const tag = suitTag(x, states[k], suit, con, line);
      return x.id === suitSlot ? `<div class="open">${tag}${body}</div>` : tag;
    }).join("");
    let others = `<div class="others">${SUIT_SLOTS.map((x, k) => (x.side ? "" : `<button type="button" data-act="refit-slot" data-slot="${x.id}"${x.id === suitSlot ? ' class="active"' : ""}>${slotKey(k)} ${x.label}${states[k] ? `<i class="need ${states[k]}"></i>` : ""}</button>`)).join("")}</div>`;
    if (!slot.side) {
      let torso = 0;
      const spots = slot.id !== "equipment" ? "" : `<div class="spots">${mounts.map((p, k) =>
        `<button type="button" data-act="refit-mount" data-mount="${k}" class="${k === suitMount ? "active" : ""}${(suit.modules || [])[k] ? " on" : ""}">${esc(partName(p).toUpperCase())}${p === "torso" ? ` ${++torso}` : ""}</button>`).join("")}</div>`;
      others = `<div class="open">${spots}${body}</div>${others}`;
    }

    // The plate under it: whether it would launch (and without what), what mending it takes, and
    // what it flies like, with what's looked at on it.
    const st = con.stats || {};
    const then = chosen?.then || st;
    const lacks = con.lacks || [];
    const mend = con.mend || 0;
    const ready = con.launch ? ["bad", `Can't launch: ${esc(con.launch)}`]
      : lacks.length ? ["bad", `No ${esc(lacks.join(", ").toLowerCase())}: it would launch without`]
      : mend ? ["warn", "Damaged: it would launch as it stands"]
      : ["", "Ready to launch: board at its hatch, up the stairs"];
    const nums = [["mass_kg", "MASS", (x) => `${(x / 1000).toFixed(1)} t`, true], ["delta_v", "DELTA-V", (x) => fmt(Math.round(x))], ["accel_g", "ACCEL", (x) => `${x.toFixed(1)} g`]];
    const plate = `<div class="nameplate"><div class="top"><span class="who-is">${esc((line?.name || suit.line).toUpperCase())}</span><span class="ready ${ready[0]}">${ready[1]}</span></div>` +
      `<div class="nums">${nums.map(([k, label, read, less]) => {
        const a = read(st[k] || 0);
        const b = read(then[k] ?? st[k] ?? 0);
        return `<span><span class="lbl">${label}</span><span class="${a === b ? "" : then[k] > st[k] !== !!less ? "up" : "down"}">${b}</span></span>`;
      }).join("")}</div>` +
      // The crew's one job: back as it launched, at the payslip's price.
      (mend ? button(mend > v.credits ? `MEND IT ALL: ${fmt(mend)} CR, YOU HAVE ${fmt(v.credits)}` : `<kbd>M</kbd>MEND IT ALL FOR ${fmt(mend)} CR`, { act: "mend" }, "go mend", mend > v.credits) : "") + `</div>`;
    return `<div class="refit"><div class="refit-pad"></div><svg class="leads" aria-hidden="true"></svg>` +
      `<div class="side l">${side("l")}</div><div class="side r">${side("r")}<div class="push"></div>${others}</div>${plate}</div>`;
  }
  const suitPickKey = () => (suitSlot === "equipment" ? `equipment.${suitMount}` : suitSlot);

  // Where each part is on the screen, as the game has it (shares of the window, x and y; a part
  // that's gone, where it would hang), and the lines from the tags to them.
  let marks = {};
  function marksIn(m) {
    marks = m || {};
    drawLeads();
  }
  function drawLeads() {
    const svg = document.querySelector("#term-body .leads");
    if (!svg) return;
    const w = window.innerWidth, h = window.innerHeight;
    svg.setAttribute("viewBox", `0 0 ${w} ${h}`);
    let out = "";
    for (const tag of document.querySelectorAll("#term-body .tag")) {
      const to = marks[tag.dataset.slot];
      if (!to) continue;
      const r = tag.getBoundingClientRect();
      const left = r.left + r.width / 2 < w / 2;
      const [x0, y0] = [left ? r.right : r.left, r.top + Math.min(r.height / 2, 28)];
      const [x, y] = [to[0] * w, to[1] * h];
      const bend = x0 + (x - x0) * 0.4;
      const d = `M${x0.toFixed(0)} ${y0.toFixed(0)}L${bend.toFixed(0)} ${y0.toFixed(0)}L${x.toFixed(1)} ${y.toFixed(1)}`;
      const c = tag.dataset.state;
      out += `<path class="under" d="${d}"/><path class="${c}" d="${d}"/><circle class="${c}" cx="${x.toFixed(1)}" cy="${y.toFixed(1)}" r="5"/>`;
    }
    svg.innerHTML = out;
  }
  window.addEventListener("resize", drawLeads);

  // The keys of a terminal: ↑↓ a row (or a card), ←→ its kinds (or the equipment's mounts), Enter the
  // one thing to do; at the suit 1 to 9 a part, and M the crew's mending. Not while typing, but for
  // Enter.
  function termKey(e) {
    if (e.repeat && !e.key.startsWith("Arrow")) return false;
    const el = e.target;
    if (el instanceof HTMLSelectElement || (el instanceof HTMLButtonElement && (e.key === "Enter" || e.key === " "))) return false;
    if (e.key === "Enter") {
      const b = document.querySelector("#term-body .go:not(:disabled):not(.mend)");
      b?.click();
      return !!b;
    }
    if (el instanceof HTMLInputElement) return false;
    const suit = tab === "suit" && suitViewOn;
    if (suit && /^[1-9]$/.test(e.key)) {
      suitSlot = SUIT_SLOTS[Number(e.key) - 1]?.id || suitSlot;
      renderTerminal();
      return true;
    }
    if (suit && (e.key === "m" || e.key === "M")) {
      document.querySelector("#term-body .mend:not(:disabled)")?.click();
      return true;
    }
    if (!e.key.startsWith("Arrow")) return false;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      const rows = [...document.querySelectorAll(suit ? "#term-body .rc" : "#term-body .list .pick")];
      const at = rows.findIndex((r) => r.classList.contains("chosen"));
      const next = rows[Math.max(0, Math.min(rows.length - 1, at + (e.key === "ArrowDown" ? 1 : -1)))];
      if (next && !next.classList.contains("chosen")) next.click();
    } else {
      const kinds = [...document.querySelectorAll(suit ? "#term-body .spots button" : "#term-body .chips button")];
      const at = kinds.findIndex((b) => b.classList.contains("active"));
      if (kinds.length) kinds[(at + (e.key === "ArrowRight" ? 1 : kinds.length - 1)) % kinds.length].click();
    }
    document.querySelector(suit ? "#term-body .rc.chosen" : "#term-body .list .chosen")?.scrollIntoView({ block: "nearest" });
    return true;
  }

  // Drag across the suit to turn it, the wheel to come nearer: asked of the game a frame at a time.
  let suitDrag = null;
  let suitSent = 0;
  function suitCamAsk() {
    if (suitSent) return;
    suitSent = requestAnimationFrame(() => {
      suitSent = 0;
      if (suitViewOn) send("suit_view", { on: true, yaw: suitCam.yaw, zoom: suitCam.zoom });
    });
  }
  function suitPointer(e) {
    if (e.type === "pointerdown") {
      if (!(e.target instanceof Element) || !e.target.closest(".refit-pad")) return;
      suitDrag = { x: e.clientX, yaw: suitCam.yaw };
      e.target.closest(".refit-pad").setPointerCapture?.(e.pointerId);
    } else if (e.type === "pointermove" && suitDrag) {
      suitCam.yaw = Math.max(-0.75, Math.min(0.75, suitDrag.yaw - (e.clientX - suitDrag.x) * 0.006));
      suitCamAsk();
    } else if (e.type === "pointerup" || e.type === "pointercancel") {
      suitDrag = null;
    }
  }
  function suitWheel(e) {
    if (!(e.target instanceof Element) || !e.target.closest(".refit-pad")) return;
    e.preventDefault();
    suitCam.zoom = Math.max(0.8, Math.min(2.4, suitCam.zoom * Math.exp(-e.deltaY * 0.0015)));
    suitCamAsk();
  }


  // The Colony Exchange: what each thing fetches and costs, and a ticket for the one picked: how much
  // of it, and what the lot would fetch or cost right now, read off the book level by level (the
  // colony re-prices as it buys: `bc_econ::exchange::LEVELS`). Under "name your own price" is the
  // book, and an order that can wait on it for other pilots.
  const restOn = () => !!draft("rest", true);
  // The pilot's own ways to trade an item: how much, and the price they'd name.
  const sellable = (slug) => stockOf(slug) > 0 && quoteOf(slug)?.bid != null;
  const qtyOf = (slug) => num(`qty:${slug}`, isBulk(slug) ? (stockOf(slug) ? Math.min(stockOf(slug), 1000) : 1000) : 1);
  function ownPrice(slug) {
    const q = quoteOf(slug) || {};
    return num(`price:${side}:${slug}`, (side === "buy" ? q.ask ?? q.last : q.bid ?? q.last) ?? items.get(slug)?.value ?? 0);
  }
  // A trade now, whatever the price: how much of it would go, what for (a sale's fee taken off), the
  // worst price it reaches, and why it can't be, if it can't.
  function tradeNow(slug, way) {
    const q = quoteOf(slug) || {};
    const book = hangar?.book?.depth.item === slug ? hangar.book.depth : null;
    const levels = way === "sell" ? book?.bids ?? (q.bid != null ? [{ price: q.bid, qty: q.bid_qty }] : [])
      : book?.asks ?? (q.ask != null ? [{ price: q.ask, qty: q.ask_qty }] : []);
    const want = qtyOf(slug);
    let left = want, total = 0, limit = 0;
    for (const l of levels) {
      const n = Math.min(left, l.qty);
      if (n <= 0) break;
      total += worth(slug, l.price, n);
      limit = l.price;
      left -= n;
    }
    const got = want - left;
    const credits = hangar?.view?.credits ?? 0;
    const held = stockOf(slug);
    const why = !levels.length ? (way === "sell" ? "NOBODY'S BUYING IT" : "NOBODY'S SELLING IT")
      : !want ? "HOW MUCH?"
      : way === "sell" && !held ? "YOU HOLD NONE"
      : way === "sell" && want > held ? `YOU HOLD ${amount(slug, held).toUpperCase()}`
      : way === "buy" && worth(slug, limit, got) > credits ? `${fmt(total)} CR: YOU HAVE ${fmt(credits)}`
      : "";
    if (way === "sell") total -= Math.floor((total * (hangar?.market?.fee_bp || 0)) / 10000);
    return { got, total, limit, why, credits };
  }
  function renderExchange() {
    const m = hangar?.market;
    if (!m) return `<div class="list"><div class="none">Waiting for the exchange…</div></div>`;
    const quotes = m.quotes.filter((q) => items.has(q.item) && kindOf(q.item) === exFilter &&
      !(exFilter === "parts" && q.bid == null && q.ask == null && !q.volume && !stockOf(q.item)));
    const price = (p) => (p != null ? fmt(p) : "–");
    let rows = quotes.map((q) => {
      const held = stockOf(q.item);
      return `<tr class="pick${q.item === watching ? " chosen" : ""}" data-act="watch" data-item="${esc(q.item)}"><td>${esc(nameOf(q.item))}</td>` +
        `<td class="num dim">${held ? amount(q.item, held) : ""}</td><td class="num ${q.bid != null ? "good" : "dim"}">${price(q.bid)}</td><td class="num ${q.ask != null ? "cost" : "dim"}">${price(q.ask)}</td></tr>`;
    }).join("");
    if (m.orders.length) {
      rows += `<tr class="group"><td colspan="4">YOUR ORDERS, WAITING ON THE BOOK</td></tr>` + m.orders.map((o) =>
        `<tr><td>${esc(nameOf(o.item))}<small>${o.side === "buy" ? "buying" : "selling"} ${amount(o.item, o.qty)} at ${fmt(o.price)} ${unit(o.item)}</small></td><td></td><td></td>` +
        `<td class="act">${button("CANCEL", { act: "cancel-order", id: o.id })}</td></tr>`).join("");
    }
    const out = chips("ex-filter", KINDS, exFilter) +
      list([[exFilter === "goods" ? "CREDITS A TONNE" : "CREDITS EACH"], ["YOU HOLD", 1], ["YOU GET", 1], ["YOU PAY", 1]], rows);
    const it = items.get(watching);
    if (!it || kindOf(watching) !== exFilter) return out;
    const slug = watching;
    const held = stockOf(slug);
    const book = hangar.book?.depth.item === slug ? hangar.book : null;
    let t = `<div class="ticket"><div class="tk-name">${esc(it.name)}</div><p class="tk-line">You hold ${held ? amount(slug, held) : "none"}. ` +
      (it.lodestar ? "Lodestar technology: the colony won't touch it, only pilots." : it.colony_buys && it.colony_sells ? "The colony buys and sells it." : it.colony_buys ? "The colony buys it." : it.colony_sells ? "The colony sells it." : "Only pilots trade it.") + `</p>`;
    t += stepper(`qty:${slug}`, slug, qtyOf(slug), held);
    if (!ownOpen) {
      const act = (way, main) => {
        const x = tradeNow(slug, way);
        const label = x.why || `${way === "sell" ? "SELL" : "BUY"}${x.got < qtyOf(slug) ? ` ${amount(slug, x.got).toUpperCase()}` : ""} FOR ${fmt(x.total)} CR`;
        const attrs = { act: "trade", side: way };
        return main ? go(label, attrs, !!x.why) : x.why ? "" : button(label, attrs, "alt");
      };
      const sellFirst = sellable(slug) && shopping?.item !== slug;
      t += `<div class="acts">${act(sellFirst ? "sell" : "buy", true)}${act(sellFirst ? "buy" : "sell", false)}` +
        `${shopping?.item === slug ? button(`Back to the ${shopping.from}`, { act: "tab", tab: shopping.from }, "bare") : ""}` +
        `${button("Name your own price", { act: "own-price", on: "1" }, "bare")}</div>`;
      return out + t + `</div>`;
    }
    const hist = book?.history || [];
    if (hist.length > 1) {
      const lo = Math.min(...hist), hi = Math.max(...hist), span = Math.max(1, hi - lo);
      const pts = hist.map((p, i) => `${((i / (hist.length - 1)) * 100).toFixed(1)},${(52 - ((p - lo) / span) * 44).toFixed(1)}`).join(" ");
      t += `<div><svg class="spark" viewBox="0 0 100 60" preserveAspectRatio="none"><polyline points="${pts}"/></svg><div class="note">The last hour: ${lo === hi ? fmt(lo) : `${fmt(lo)} to ${fmt(hi)}`} ${unit(slug)}</div></div>`;
    }
    const levels = (l, cls) => (l || []).slice(0, 4).map((x) => `<div><span class="${cls}">${fmt(x.price)}</span><span class="dim">${amount(slug, x.qty)}</span></div>`).join("") || `<div class="dim">None</div>`;
    t += `<div class="book"><div><h3>BUYING</h3>${levels(book?.depth.bids, "good")}</div><div><h3>SELLING</h3>${levels(book?.depth.asks, "cost")}</div></div>`;
    const p = ownPrice(slug);
    const total = worth(slug, p, qtyOf(slug));
    const fee = Math.floor((total * (m.fee_bp || 0)) / 10000);
    t += `<div class="duo">${button("SELL", { act: "side", side: "sell" }, side === "sell" ? "active" : "")}${button("BUY", { act: "side", side: "buy" }, side === "buy" ? "active" : "")}</div>` +
      `<div class="form"><label><span class="lbl">PRICE, ${unit(slug)}</span>${input(`price:${side}:${slug}`, draft(`price:${side}:${slug}`, String(p)), 'inputmode="numeric"')}</label>` +
      `<label class="tick"><input type="checkbox" data-key="rest" ${restOn() ? "checked" : ""}> <span>What doesn't go at once waits on the book</span></label></div>` +
      `<div class="acts">${go(side === "buy" ? `OFFER ${fmt(total)} CR` : `ASK ${fmt(total)} CR`, { act: "order" }, !total || (side === "sell" && qtyOf(slug) > held))}` +
      `<div class="note">${side === "buy" ? "Held from your credits until it fills." : `The colony takes a ${fmt(fee)} CR fee as it sells.`}</div>` +
      `${button("Back to today's price", { act: "own-price", on: "" }, "bare")}</div>`;
    return out + t + `</div>`;
  }

  // The Charter Board: contracts (the colony's, the militia's, other pilots'), the colony's great
  // works and the charter vote, the Most Wanted, and posting a contract. Rewards are the server's:
  // a pilot's are in escrow.
  const BOARD = [["contracts", "CONTRACTS"], ["works", "GREAT WORKS"], ["wanted", "MOST WANTED"], ["post", "POST ONE"]];
  function renderCharter() {
    const b = hangar?.charter;
    if (!b) return `<div class="list"><div class="none">Waiting for the Charter Board…</div></div>`;
    pickAt = `board.${boardView}`;
    const view_ = { contracts: renderContracts, works: renderWorks, wanted: renderWanted, post: renderPost }[boardView];
    return chips("board-view", BOARD, boardView) + view_(b);
  }
  function renderContracts(b) {
    const jobOf = (c) => (c.task.kind === "supply" ? `${esc(nameOf(c.task.item))}, ${amount(c.task.item, c.task.qty)}` : "Patrol");
    // (Open on the first they could deliver to.)
    const ready_ = b.contracts.filter((c) => !c.mine && c.task.kind === "supply" && stockOf(c.task.item));
    const on = pickOf(pickAt, ready_.concat(b.contracts).map((c) => String(c.id)));
    const from = (c) => esc(c.colony ? upper1(c.issuer.toLowerCase()) : c.issuer);
    const out = list([["CONTRACT"], ["PAYS", 1], ["LEFT", 1]], b.contracts.map((c) =>
      pickRow(String(c.id), [[`${jobOf(c)}<small>${from(c)}${c.mine ? ", yours" : c.held ? ", you have it" : c.holder ? `, ${esc(c.holder)} has it` : ""}</small>`], [`${fmt(c.reward)} CR`, "num"], [secs(c.secs_left), "num dim"]], String(c.id) === on)).join(""), "Nothing posted.");
    const c = b.contracts.find((x) => String(x.id) === on);
    if (!c) return out;
    const t = c.task;
    let body, acts;
    if (t.kind === "supply") {
      const left = t.qty - t.delivered;
      const held = stockOf(t.item);
      const n = Math.min(left, held);
      body = `<p class="tk-line">${from(c)} ${c.colony ? "wants" : "will pay for"} ${amount(t.item, t.qty)}${t.delivered ? `, ${amount(t.item, t.delivered)} of it in already` : ""}, and pays <b>${fmt(c.reward)} CR</b> for all of it, as it's delivered.${c.paid ? ` ${fmt(c.paid)} CR is paid.` : ""} You hold ${held ? amount(t.item, held) : "none"}.</p>`;
      const key = `deliver:${c.id}`;
      if (c.mine) acts = button("WITHDRAW IT", { act: "withdraw", id: c.id }, "alt");
      else {
        body += held ? stepper(key, t.item, n, n) : "";
        acts = go(held ? "DELIVER" : "NOTHING TO DELIVER", { act: "deliver", id: c.id }, !held) + (!held && quoteOf(t.item)?.ask != null ? button(`BUY ${esc(nameOf(t.item).toUpperCase())}`, { act: "shop", item: t.item, n: left }, "alt") : "");
      }
    } else {
      body = `<p class="tk-line">Down the Almagest's drones: ${from(c)} pays <b>${fmt(c.reward)} CR</b> once their bounties come to ${fmt(t.bounty)} CR.${c.holder ? ` ${c.held ? "You have" : `${esc(c.holder)} has`} ${fmt(t.earned)} CR of it so far.` : ""}</p>`;
      acts = c.held ? button("GIVE IT UP", { act: "drop-patrol", id: c.id }, "alt") : go(c.holder ? "SOMEONE HAS IT" : "TAKE IT", { act: "take-patrol", id: c.id }, !!c.holder);
    }
    return out + `<div class="ticket"><div class="tk-name">${jobOf(c)}</div>${body}<div class="acts">${acts}</div></div>`;
  }
  // The great works: each with what it still needs, a row each.
  function renderWorks(b) {
    const rows = b.works.flatMap((w) => w.work === "charter_vote" ? [[`${w.work}`, w, null]] : w.needs.map((n) => [`${w.work}:${n[0]}`, w, n]));
    const doable = rows.filter(([, w, n]) => !w.done && (!n || n[2] < n[1]));
    const on = pickOf(pickAt, (doable.length ? doable : rows).map((r) => r[0]).concat(rows.map((r) => r[0])));
    let last = null;
    const pct = (n) => Math.min(100, Math.floor((n[2] * 100) / Math.max(1, n[1])));
    const out = list([[esc(b.era_name)], ["IN", 1], ["", 1]], rows.map(([key, w, n]) => {
      const head = w === last ? "" : `<tr class="group"><td colspan="3">${esc(w.name.toUpperCase())}${w.done ? ' <span class="good">FINISHED</span>' : ""}</td></tr>`;
      last = w;
      return head + (n ? pickRow(key, [[esc(nameOf(n[0]))], [`${amount(n[0], n[2])} of ${fmt(n[1])}`, "num"], [`${pct(n)}%`, "num"]], key === on)
        : pickRow(key, [["Signatures"], [`${b.signatures} of ${b.signatures_needed}`, "num"], ["", "num"]], key === on));
    }).join(""));
    const [, w, n] = rows.find((r) => r[0] === on) || [];
    if (!w) return out;
    let t = `<div class="ticket"><div class="tk-name">${esc(w.name)}</div><p class="tk-line">${esc(w.summary)}</p>`;
    if (!n) {
      t += `<p class="tk-line">${b.signed ? "You signed." : w.open ? "" : w.done ? "" : "The vote opens when the era's works are finished."}</p>` +
        (w.open && !b.signed ? `<div class="acts">${go("SIGN THE CHARTER", { act: "sign" })}</div>` : "");
    } else {
      const [item, need, have] = n;
      const held = stockOf(item);
      const most = Math.min(need - have, held);
      t += `<div class="needs"><span>${esc(nameOf(item))}</span><span>${amount(item, have)} <small>of ${fmt(need)}</small></span></div><div class="meter"><i style="width:${pct(n)}%"></i></div>`;
      if (!w.done && have < need) {
        t += (held ? stepper(`give:${w.work}:${item}`, item, most, most) : `<p class="tk-line">You hold none.</p>`) +
          `<div class="acts">${go(held ? "GIVE IT TO THE WORK" : "NOTHING TO GIVE", { act: "contribute", work: w.work, item }, !held)}</div>`;
      }
      t += `<p class="tk-line">It pays ${b.works_pct}% of what the colony's desks do, and in standing: yours is <b>${fmt(b.standing)}</b>.</p>`;
    }
    if (w.top.length) t += `<p class="tk-line">Most given: ${w.top.map(([who, s]) => `${esc(who)} ${fmt(s)}`).join(", ")}${w.mine ? `. You: ${fmt(w.mine)}` : ""}</p>`;
    return out + t + `</div>`;
  }
  // Posting a contract: what's wanted, how much, and the reward, held in escrow.
  function renderPost(b) {
    const pick = draft("post:item", "mat.steel");
    const qty = num("post:qty", isBulk(pick) ? 1000 : 1);
    const reward = num("post:reward", worth(pick, items.get(pick)?.value || 0, qty));
    const goods = catalogue.items.filter((i) => ["ore", "material", "weapon", "module", "kit", "part"].includes(i.kind));
    return `<div class="list"><div class="none"><p class="tk-line">Ask other pilots for something. Your reward is held in escrow until it's delivered to your stores, and what isn't delivered in time comes back. Up to ${b.max_posted} at once.</p>` +
      `<h3></h3><div class="form"><label><span class="lbl">WANTED</span><select data-key="post:item">${goods.map((i) => `<option value="${esc(i.slug)}"${i.slug === pick ? " selected" : ""}>${esc(i.name)}</option>`).join("")}</select></label>` +
      `<label><span class="lbl">${isBulk(pick) ? "HOW MUCH, KG" : "HOW MANY"}</span>${input("post:qty", draft("post:qty", String(qty)), 'inputmode="numeric"')}</label>` +
      `<label><span class="lbl">REWARD, CR</span>${input("post:reward", draft("post:reward", String(reward)), 'inputmode="numeric"')}</label>` +
      `<label><span class="lbl">OPEN FOR, HOURS</span>${input("post:hours", draft("post:hours", "24"), 'inputmode="numeric"')}</label></div>` +
      `<h3></h3>${go(`POST IT FOR ${fmt(reward)} CR`, { act: "post" }, !qty || !reward)}</div></div>`;
  }
  // The Most Wanted: the Almagest's aces, one out among the drones at a time, each with a bounty on
  // it, who downed each last, the ladder, and the pilot's terms (the bounty paid, or its wreck). The
  // Board signs a wreck over only to pilots of standing: the button stays, and the server says so.
  function renderWanted(b) {
    const aces = b.wanted || [];
    const now = Date.now() / 1000;
    const on = pickOf(pickAt, aces.map((w) => w.name));
    const out = list([["ACE"], ["BOUNTY", 1]], aces.map((w) =>
      pickRow(w.name, [[`${esc(w.name)}<small>${w.out ? '<span class="good">Out among the drones now</span>' : w.last ? `Last downed by ${esc(w.last.by)}, ${secs(Math.max(0, Math.floor(now - w.last.at)))} ago` : "Never downed"}</small>`], [`${fmt(w.bounty)} CR`, "num"]], w.name === on)).join(""));
    const ladder = b.ladder || [];
    const terms = (salvage, label) => button(label, { act: "ace-terms", salvage: salvage ? "1" : "0" }, !!b.salvage_terms === salvage ? "active" : "");
    return out + `<div class="ticket"><div class="tk-name">Your terms</div><p class="tk-line">The Almagest's aces fly among the drones one at a time, each a drone tuned by hand. Down one, and take its bounty, or have the tugs bring its wreck to your stores (if nobody gets to it first).</p>` +
      `<div class="duo">${terms(false, "THE BOUNTY")}${terms(true, "ITS WRECK")}</div>` +
      (!b.standing && !b.salvage_terms ? `<p class="tk-line">The Board signs a wreck over only to pilots of standing: deliver to the colony first.</p>` : "") +
      `<p class="tk-line">${ladder.length ? `Aces downed: ${ladder.map(([n, k]) => `${esc(n)} ${fmt(k)}`).join(", ")}${b.mine_aces ? `. You: ${fmt(b.mine_aces)}` : ""}` : "Nobody has downed one yet."}</p></div>`;
  }

  // The kitchen (docs/LIFE.md): the colony's staff cook every dish, paid for from the bay's
  // credits. How fed the pilot is and the food left in them, from the server's word (hangar.body); a
  // dish that wouldn't fit (more than half of it past the most they hold) or that they can't pay for
  // says why.
  function renderMenu() {
    const body = hangar?.body;
    const credits = hangar?.view?.credits ?? 0;
    pickAt = "menu";
    const on = pickOf(pickAt, catalogue.dishes.map((d) => d.slug));
    const out = list([["COOKED BY THE COLONY'S STAFF"], ["KEEPS YOU", 1], ["PRICE", 1]], catalogue.dishes.map((d) =>
      pickRow(d.slug, [[esc(d.name)], [secs(d.food_s), "num"], [`${fmt(d.price)} CR`, "num"]], d.slug === on)).join(""));
    const d = catalogue.dishes.find((x) => x.slug === on);
    if (!d) return out;
    const full = body && body.food_s + Math.floor(d.food_s / 2) > catalogue.body_full_s;
    const why = full ? "YOU COULDN'T EAT ANOTHER BITE" : credits < d.price ? `YOU HAVE ${fmt(credits)} CR` : "";
    const fed = String(body?.fed || "fed").replace("_", " ");
    const hungry = fed === "hungry" || fed === "starving";
    return out + `<div class="ticket"><div class="tk-name">${esc(d.name)}</div>` +
      (body ? `<p class="tk-line${hungry ? " bad" : ""}">You're ${esc(fed)}: ${body.food_s > 0 ? `${secs(body.food_s)} of food in you` : "nothing in you"}${body.well_fed_s > 0 ? `, and well fed for ${secs(body.well_fed_s)}` : ""}.</p>` +
        `<div class="meter"><i style="width:${Math.min(100, (100 * body.food_s) / Math.max(1, catalogue.body_full_s))}%"></i></div>` : `<p class="tk-line">Waiting for word of how fed you are…</p>`) +
      `<p class="tk-line">Full is ${secs(catalogue.body_full_s)}. Hungry, you bear less G in flight, and starving, less still.</p>` +
      `<div class="acts">${go(why || `EAT FOR ${fmt(d.price)} CR`, { act: "eat", dish: d.slug }, !!why)}</div></div>`;
  }

  // Replacing a focused field blurs it, and a blur can fire events that would render again from
  // inside this render: once at a time.
  let rendering = false;
  function renderTerminal() {
    if (rendering) return;
    rendering = true;
    try {
      drawTerminal();
    } finally {
      rendering = false;
    }
  }

  function drawTerminal() {
    for (const b of document.querySelectorAll("[data-tab]")) b.classList.toggle("active", b.dataset.tab === tab);
    $("term-credits").textContent = hangar?.view ? `${fmt(hangar.view.credits)} CR` : "";
    // Keep the field being typed in.
    const active = document.activeElement;
    const key = active && active.dataset ? active.dataset.key : null;
    // Its selection too, not only the caret: a field selected to type over, redrawn as the book
    // moved, would take the typing in front of what was there ("50" into "1000": "501000").
    const caret = key && typeof active.selectionStart === "number" ? [active.selectionStart, active.selectionEnd] : null;
    const body = $("term-body");
    const scrolls = [".list", ".ticket", ".rcs"].map((q) => [q, body.querySelector(q)?.scrollTop || 0]);
    // The draft is tried on the suit only on the paint's own slot (`renderSuit`).
    if (tab !== "suit") paintPreview(null);
    const render = { fabricator: renderFabricator, stores: renderStores, suit: renderSuit, exchange: renderExchange, charter: renderCharter, menu: renderMenu }[tab];
    body.innerHTML = render ? render() : "";
    for (const [q, y] of scrolls) if (y) body.querySelector(q)?.scrollTo(0, y);
    // The suit's console has no column: the game's camera stands off the suit while it's open.
    const refit = tab === "suit" && !!body.querySelector(".refit");
    $("terminal").classList.toggle("refitting", refit);
    suitView(refit);
    if (refit) drawLeads();
    if (key) {
      const el = body.querySelector(`[data-key="${CSS.escape(key)}"]`);
      if (el) {
        el.focus();
        if (caret != null && el.setSelectionRange) el.setSelectionRange(caret[0], caret[1]);
      }
    }
    const log = $("term-log");
    log.innerHTML = (hangar?.log || [])
      .slice(-3)
      .reverse()
      .map(([text, ok]) => `<div class="${ok ? "ok" : "no"}">${esc(ok ? text : `CAN'T: ${String(text).toUpperCase()}`)}</div>`)
      .join("");
  }

  function watch(slug) {
    if (slug === watching) return;
    watching = slug;
    if (slug !== shopping?.item) shopping = null;
    ownOpen = false;
    ask({ t: "watch", item: slug || null });
  }

  // The board comes from the server only while its tab is open.
  let boardOn = false;
  function watchBoard(on) {
    if (on === boardOn) return;
    boardOn = on;
    ask({ t: "watch_board", on });
  }

  function openTab(t) {
    tab = t;
    watchBoard(t === "charter");
    if (t === "exchange" && !watching) {
      const held = hangar?.view?.stock?.find(([s]) => isBulk(s));
      watch(held ? held[0] : "ore.nickel_iron");
      exFilter = "goods";
    }
    // The stores open on a kind there's something of.
    if (t === "stores" && hangar?.view) {
      const full = (f) => (f === "parts" ? hangar.view.parts.length > 0 : hangar.view.stock.some(([s, q]) => q > 0 && kindOf(s) === f));
      if (!full(storesFilter)) storesFilter = KINDS.map((k) => k[0]).find(full) || "goods";
    }
    // A tab opens at its top: the scroll kept through redraws is the last one's.
    $("term-body").replaceChildren();
    renderTerminal();
  }

  function onTerminalClick(e) {
    const el = e.target instanceof Element ? e.target.closest("[data-act]") : null;
    if (!el) return;
    const d = el.dataset;
    switch (d.act) {
      case "fab-filter":
        fabFilter = d.f;
        break;
      case "stores-filter":
        storesFilter = d.f;
        break;
      case "board-view":
        boardView = d.f;
        break;
      case "ex-filter": {
        exFilter = d.f;
        const first = kindOf(watching) !== d.f && hangar?.market?.quotes.find((q) => kindOf(q.item) === d.f && (d.f !== "parts" || q.bid != null));
        if (first) watch(first.item);
        break;
      }
      case "pick":
        picked[pickAt] = d.item;
        break;
      case "tab":
        return openTab(d.tab);
      case "step":
        drafts[d.for] = String(stepped(d.item, num(d.for, d.n), Number(d.by)));
        break;
      case "all":
        drafts[d.for] = d.n;
        break;
      case "own-price":
        ownOpen = !!d.on;
        side = sellable(watching) ? "sell" : "buy";
        break;
      // To the Exchange for so much of it, and back.
      case "shop": {
        const item = d.item || hangar?.market?.quotes.find((q) => kindOf(q.item) === d.kind && q.ask != null)?.item;
        if (!item) return;
        shopping = { item, from: tab };
        watch(item);
        exFilter = kindOf(item);
        if (d.n) drafts[`qty:${item}`] = d.n;
        return openTab("exchange");
      }
      case "make": {
        const n = Math.max(1, num(`batches:${d.item}`, 1));
        ask({ t: "craft", item: d.item, batches: n });
        return;
      }
      case "cancel-job":
        ask({ t: "cancel_job", station: d.station, index: Number(d.index) });
        return;
      case "fit":
        ask({ t: "fit", item: d.item });
        return;
      case "swap":
        // What's there comes off into the stores, then the other goes on.
        ask({ t: "strip", slot: d.kind === "part" ? { kind: "part", part: d.part } : { kind: "module", module: Number(d.module) } });
        ask({ t: "fit", item: d.item });
        return;
      case "refit-slot":
        suitSlot = d.slot;
        break;
      case "refit-pick":
        suitPick[suitPickKey()] = d.key;
        break;
      case "refit-mount":
        suitMount = Number(d.mount);
        break;
      case "paint-pick": {
        const now = hangar?.console?.paint?.now;
        if (!now) return;
        paintDraft = { ...(paintDraft || now), [d.ch]: d.slug };
        suitPick.paint = `paint.${d.ch}`;
        break;
      }
      case "paint-reset":
        paintDraft = null;
        break;
      case "paint-factory": {
        const p = hangar?.console?.paint;
        if (!p) return;
        paintDraft = { ...p.factory, decal: "none" };
        break;
      }
      case "paint":
        if (paintDraft) ask({ t: "paint", paint: paintDraft });
        return;
      case "scrap":
        ask({ t: "scrap", item: d.item });
        return;
      case "fuel":
        ask({ t: "fuel", grade: d.grade });
        return;
      case "strip-part":
        ask({ t: "strip", slot: { kind: "part", part: d.part } });
        return;
      case "strip-mount":
        ask({ t: "strip", slot: { kind: "mount", mount: Number(d.mount) } });
        return;
      case "repair":
        ask(d.part ? { t: "repair", part: d.part } : { t: "repair" });
        return;
      case "mend":
        ask({ t: "mend" });
        return;
      case "overhaul":
        ask(d.part ? { t: "overhaul", part: d.part } : { t: "overhaul" });
        return;
      case "strip-module":
        ask({ t: "strip", slot: { kind: "module", module: Number(d.module) } });
        return;
      case "dismantle":
        if (confirm("Strip the suit bare, torso and all, into the stores?")) ask({ t: "dismantle" });
        return;
      case "sell":
        watch(d.item);
        exFilter = kindOf(d.item);
        shopping = null;
        return openTab("exchange");
      case "watch":
        watch(d.item);
        break;
      case "side":
        side = d.side;
        break;
      // Now, at whatever the book gives: a little past the worst price read off it, which may have
      // moved by the time it's there (it trades at the book's own prices, best first).
      case "trade": {
        const x = tradeNow(watching, d.side);
        if (x.why) return;
        const past = d.side === "sell" ? Math.max(1, Math.floor(x.limit * 0.98)) : Math.ceil(x.limit * 1.02);
        const price = d.side === "buy" && worth(watching, past, x.got) > x.credits ? x.limit : past;
        ask({ t: "order", item: watching, side: d.side, price, qty: x.got, rest: false });
        return;
      }
      case "order": {
        const price = ownPrice(watching);
        const qty = qtyOf(watching);
        if (price > 0 && qty > 0) ask({ t: "order", item: watching, side, price, qty, rest: restOn() });
        return;
      }
      case "cancel-order":
        ask({ t: "cancel_order", id: Number(d.id) });
        return;
      case "deliver": {
        const qty = Math.floor(Number(draft(`deliver:${d.id}`, "0")) || 0);
        const c = hangar?.charter?.contracts.find((x) => x.id === Number(d.id));
        const dflt = c && c.task.kind === "supply" ? Math.min(c.task.qty - c.task.delivered, stockOf(c.task.item)) : 0;
        const n = `deliver:${d.id}` in drafts ? qty : dflt;
        if (n > 0) ask({ t: "deliver", id: Number(d.id), qty: n });
        return;
      }
      case "withdraw":
        ask({ t: "withdraw", id: Number(d.id) });
        return;
      case "take-patrol":
        ask({ t: "take_patrol", id: Number(d.id) });
        return;
      case "drop-patrol":
        ask({ t: "drop_patrol", id: Number(d.id) });
        return;
      case "contribute": {
        const w = hangar?.charter?.works.find((x) => x.work === d.work);
        const need = w?.needs.find(([i]) => i === d.item);
        const key = `give:${d.work}:${d.item}`;
        const dflt = need ? Math.min(need[1] - need[2], stockOf(d.item)) : 0;
        const n = key in drafts ? Math.floor(Number(drafts[key]) || 0) : dflt;
        if (n > 0) ask({ t: "contribute", work: d.work, item: d.item, qty: n });
        return;
      }
      case "sign":
        ask({ t: "sign" });
        return;
      case "ace-terms":
        ask({ t: "ace_terms", salvage: d.salvage === "1" });
        return;
      case "eat":
        ask({ t: "eat", dish: d.dish });
        return;
      case "post": {
        const item = draft("post:item", "mat.steel");
        const qty = Math.floor(Number(draft("post:qty", isBulk(item) ? "1000" : "1")) || 0);
        const reward = Math.floor(Number(draft("post:reward", String(worth(item, items.get(item)?.value || 0, qty)))) || 0);
        const hours = Math.floor(Number(draft("post:hours", "24")) || 0);
        if (qty > 0 && reward > 0 && hours > 0) ask({ t: "post", item, qty, reward, hours });
        return;
      }
      default:
        return;
    }
    renderTerminal();
  }

  function onTerminalInput(e) {
    const el = e.target;
    if (!(el instanceof HTMLInputElement || el instanceof HTMLSelectElement) || !el.dataset.key) return;
    drafts[el.dataset.key] = el.type === "checkbox" ? el.checked : el.value;
    // A new item to post for: its quantity and reward start again from its value.
    if (el.dataset.key === "post:item") {
      delete drafts["post:qty"];
      delete drafts["post:reward"];
    }
    if (el.dataset.key === "post:qty") delete drafts["post:reward"];
    // Totals follow what's typed; the field itself is kept as it is.
    if (tab === "exchange" || tab === "fabricator" || tab === "charter") renderTerminal();
  }

  // `suitSlot`: the gallery's, to show the suit's console on a slot.
  const suitSlotIn = (slot) => {
    suitSlot = slot || "";
    suitMount = -1;
  };
  window.bcUi = { init, update, settings: renderSettings, catalogue: catalogueIn, hangar: hangarIn, front, suitSlot: suitSlotIn, marks: marksIn, report: reportIn };

  // --- What the player does. ---
  document.addEventListener("DOMContentLoaded", () => {
    $("launch").addEventListener("submit", launch);
    $("wallet-button").addEventListener("click", connectWallet);
    $("elo-button").addEventListener("click", signInWithElo);
    freshNonce();
    setInterval(freshNonce, NONCE_EVERY_MS);
    $("guest-button").addEventListener("click", flyAsGuest);
    $("wallet-cancel").addEventListener("click", () => $("wallet-pick").close());
    store("bc.wallet", ""); // the pick this page kept before the platform's key
    started = true;
    showWallet();
    resume();
    // The phone row appears once the platform's config says it may.
    loadWalletConfig().then(() => {
      if (phoneOn()) walletAppeared();
    });
    // The terminals: one listener for all their buttons and fields.
    // The radio's line: Enter says it, Esc closes it; what's typed here isn't the game's.
    $("chat-input").addEventListener("keydown", (e) => {
      if (e.key === "Enter" || e.key === "Escape") {
        e.preventDefault();
        const text = e.target.value.trim();
        if (e.key === "Enter" && text) send("say", { text });
        e.target.value = "";
        send("chat", { open: false });
        send("resume");
      }
      e.stopPropagation();
    });
    // The report composer: Enter sends, Esc closes, Tab (and a click) picks the kind; what's typed
    // here isn't the game's.
    $("report-input").addEventListener("keydown", (e) => {
      if (e.key === "Enter" && !e.isComposing) {
        e.preventDefault();
        sendReport();
      } else if (e.key === "Escape") {
        e.preventDefault();
        closeReport();
      } else if (e.key === "Tab") {
        e.preventDefault();
        const at = REPORT_KINDS.indexOf(composer.kind) + (e.shiftKey ? -1 : 1);
        pickKind(REPORT_KINDS[(at + REPORT_KINDS.length) % REPORT_KINDS.length]);
      }
      e.stopPropagation();
    });
    for (const b of document.querySelectorAll("#report-kinds [data-kind]")) {
      b.addEventListener("click", () => {
        pickKind(b.dataset.kind);
        $("report-input").focus();
      });
    }
    $("report-send").addEventListener("click", sendReport);
    $("report-close").addEventListener("click", closeReport);
    for (const b of document.querySelectorAll("[data-report]")) b.addEventListener("click", openReport);
    $("term-body").addEventListener("click", onTerminalClick);
    $("term-body").addEventListener("input", onTerminalInput);
    for (const t of ["pointerdown", "pointermove", "pointerup", "pointercancel"]) $("term-body").addEventListener(t, suitPointer);
    $("term-body").addEventListener("wheel", suitWheel, { passive: false });
    for (const b of document.querySelectorAll("[data-tab]")) {
      b.addEventListener("click", () => openTab(b.dataset.tab));
    }
    // Survival rules: nothing to choose on the title but a callsign. The game server's (boot.js: the page's own, or the
    // one config.js names), again every half minute while the front screen is up.
    askStatus();
    setInterval(() => {
      if (view.screen === "title" && !document.hidden) askStatus();
    }, 30000);
    // The front screen: its choices, and the way back to the store.
    for (const b of document.querySelectorAll("#title button[data-pane]")) {
      b.addEventListener("click", () => openPane(b.dataset.pane));
    }
    $("title-settings").addEventListener("click", () => send("settings", { show: true }));
    show($("front-site"), SITE === "");
    // A long column's chips: to its section.
    document.addEventListener("click", (e) => {
      const b = e.target instanceof Element ? e.target.closest("[data-jump]") : null;
      b?.closest(".sheet").querySelectorAll(".sheet-body section")[Number(b.dataset.jump)]?.scrollIntoView({ block: "start" });
    });
    // In the game (boot.js says: not the gallery, a showcase, the echo spike or an autoplay), the
    // front screen is up at once and takes the boot's failure (what happened, RELOAD, TRY WEBGL 2,
    // COPY DETAILS) under LAUNCH; the boot's own screen goes for good.
    const html = document.documentElement;
    if (html.classList.contains("front-early")) {
      $("front-boot").append($("boot-error"));
      html.classList.add("front-up");
      update(view);
    }
    $("reload").addEventListener("click", () => location.reload());
    $("cancel").addEventListener("click", () => send("cancel"));
    for (const b of document.querySelectorAll("[data-cmd]")) {
      b.addEventListener("click", () => {
        const cmd = b.dataset.cmd;
        if (cmd === "controls") send("help", { show: true });
        else if (cmd === "help-close") send("help", { show: false });
        else if (cmd === "settings") send("settings", { show: true });
        else if (cmd === "settings-close") send("settings", { show: false });
        else send(cmd);
        if (cmd === "resume" || cmd === "help-close") canvas()?.focus();
      });
    }
  });

  // Sound: the game makes the AudioContext (window.bcAudio). Browsers start it only from a
  // gesture, so any click or key wakes it; it sleeps while the tab is hidden (the game's frames
  // stop, and an engine loop would drone on).
  const wakeAudio = () => {
    const a = window.bcAudio;
    if (a && a.state === "suspended" && !document.hidden) a.resume().catch(() => {});
  };
  window.addEventListener("pointerdown", wakeAudio, true);
  window.addEventListener("keydown", wakeAudio, true);
  document.addEventListener("visibilitychange", () => {
    const a = window.bcAudio;
    if (!a) return;
    (document.hidden ? a.suspend() : a.resume()).catch(() => {});
  });
  // Ctrl is a down key, and outside fullscreen Ctrl+W (with Shift, the window) closes the tab
  // before the page ever sees the W. In a sortie the browser asks first ("Leave site?"), so a slip
  // costs a click, not the flight.
  window.addEventListener("beforeunload", (e) => {
    if (view.screen === "playing" || view.screen === "reconnecting") {
      e.preventDefault();
      e.returnValue = "";
    }
  });
  // Every menu button clicks (Launch confirms, above).
  document.addEventListener(
    "click",
    (e) => {
      const b = e.target instanceof Element ? e.target.closest("button") : null;
      if (b && b.id !== "launch-button") send("sfx", { cue: "click" });
    },
    true,
  );

  // A column of big choices (the title, the menu): the arrows go up and down it, Enter takes the first
  // when nothing else is chosen.
  function bigKey(e) {
    const nav = [...document.querySelectorAll(".bigs")].find((n) => n.checkVisibility());
    if (!nav || view.panel === "settings" || view.help) return false;
    const list = [...nav.querySelectorAll(".big")].filter((b) => b.checkVisibility() && !b.disabled);
    const at = list.indexOf(document.activeElement);
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      const down = e.key === "ArrowDown";
      list[at < 0 ? (down ? Math.min(1, list.length - 1) : list.length - 1) : (at + (down ? 1 : list.length - 1)) % list.length]?.focus();
      return true;
    }
    if (e.key !== "Enter" || e.repeat || (document.activeElement !== document.body && document.activeElement !== canvas())) return false;
    if (!list[0]?.classList.contains("first")) return false;
    list[0].click();
    return true;
  }

  // Esc, F1 and ? are the page's (Chrome keeps the Esc that ends a pointer lock to itself; the game
  // notices the lock going instead). Capture phase, so the game's canvas can't swallow them.
  // ? is F1's second key (Mac laptops need Fn for the function row, and 60% keyboards have none):
  // the web's own key for a list of shortcuts. It goes by the character, wherever the layout puts
  // it, and never reaches the game, which would read the key under it (/ opens the radio; on
  // AZERTY it's M's place, the chart). Typed into a field (the radio's line, a callsign, a
  // terminal's), it's a question mark.
  const typing = (e) =>
    e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement ||
    (view.screen === "playing" && !!view.chat);
  window.addEventListener(
    "keydown",
    (e) => {
      // F7 is the report composer's, anywhere (and never the browser's caret browsing); while it's
      // open, every key is its own.
      if (e.key === "F7") {
        e.preventDefault();
        e.stopPropagation();
        if (!e.repeat) (composer.open ? closeReport : openReport)();
        return;
      }
      if (composer.open) {
        // Esc closes it from wherever the focus went (its line handles its own).
        if (e.key === "Escape" && e.target !== $("report-input")) closeReport();
        return;
      }
      if (!e.metaKey && !e.ctrlKey && !e.altKey && (view.panel === "terminal" ? termKey(e) : bigKey(e))) {
        e.preventDefault();
        e.stopPropagation();
        return;
      }
      if (e.key === "F1" || (e.key === "?" && !e.metaKey && !typing(e))) {
        e.preventDefault();
        if (e.key === "?") e.stopPropagation();
        if (!e.repeat) send("help");
      } else if ((e.key === "e" || e.key === "E") && !e.repeat && view.panel === "terminal" &&
        !(e.target instanceof HTMLInputElement)) {
        // E again steps away from the terminal.
        e.preventDefault();
        send("resume");
        canvas()?.focus();
      } else if (e.key === "Escape" && !e.repeat && e.target !== $("chat-input")) {
        // On a page of the front screen's column, back to its first.
        if (view.screen === "title" && view.panel === "none" && !view.help && pane !== "play") openPane("play");
        else send(view.screen === "connecting" ? "cancel" : "back");
      }
    },
    true,
  );
})();
