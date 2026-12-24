
  var home = location.origin, KEY = 'hublot-connexion', tries = 0, waited = 0, asked = null, how = 'bouton';
  function mark(v) { try { if (v) sessionStorage.setItem(KEY, v); return sessionStorage.getItem(KEY); } catch (e) { return null; } }
  // Déjà essayé dans cet onglet : à l'utilisateur de cliquer sur « Remplir ».
  if (auto && mark()) { p = u = ''; return; }
  // L'utilisateur prend la main : plus rien n'est rempli.
  if (auto) ['pointerdown', 'keydown'].forEach(function (n) {
    addEventListener(n, function (e) { if (e.isTrusted) p = u = ''; }, { capture: true, once: true });
  });
  function vis(e) {
    var r = e.getBoundingClientRect();
    return r.width > 1 && r.height > 1 && r.right > 0 && r.left < innerWidth && !e.disabled &&
      (!e.checkVisibility || e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }));
  }
  function docs(w, out) {
    try { if (w.location.origin !== home) return out; out.push(w.document); for (var i = 0; i < w.frames.length; i++) docs(w.frames[i], out); } catch (e) {}
    return out;
  }
  function set(e, v) {
    var w = e.ownerDocument.defaultView;
    e.focus();
    Object.getOwnPropertyDescriptor(w.HTMLInputElement.prototype, 'value').set.call(e, v);
    ['input', 'change'].forEach(function (n) { e.dispatchEvent(new w.Event(n, { bubbles: true })); });
  }
  // Bouton de validation le plus proche du champ, en remontant dans la page.
  function button(e) {
    var no = /back|retour|pr[eé]c[eé]dent|show|hide|affich|masqu|eye|toggle|forg|oubli|lang|help|aide|close|fermer/i;
    for (var box = e.parentElement, n = 0; box && n < 10; box = box.parentElement, n++) {
      var all = [].slice.call(box.querySelectorAll('button,[role=button],input[type=submit],input[type=button],input[type=image]')).filter(function (b) {
        return vis(b) && !no.test([b.className, b.id, b.title, b.getAttribute('aria-label'), b.value, b.textContent].join(' ').slice(0, 300)) &&
          !!(e.compareDocumentPosition(b) & 4);
      });
      var strong = all.filter(function (b) { return b.getAttribute('type') === 'submit'; });
      if (all.length) return strong[0] || all[0];
    }
    return null;
  }
  function enter(e) {
    var w = e.ownerDocument.defaultView;
    ['keydown', 'keypress', 'keyup'].forEach(function (n) {
      e.dispatchEvent(new w.KeyboardEvent(n, { key: 'Enter', code: 'Enter', keyCode: 13, which: 13, bubbles: true, cancelable: true }));
    });
  }
  function go(e) {
    var b = button(e);
    if (how === 'bouton' && b) b.click();
    else if (how === 'bouton' && e.form && e.form.requestSubmit) e.form.requestSubmit();
    else enter(e);
  }
  function stop() { p = u = ''; return true; }
  function step(doc) {
    var all = [].slice.call(doc.querySelectorAll('input')).filter(vis);
    var pws = all.filter(function (e) { return e.type === 'password'; });
    if (pws.length > 1) return auto ? stop() : false;
    var texts = all.filter(function (e) {
      return /^(text|email|tel)$/.test(e.type) && !e.readOnly && e.autocomplete !== 'one-time-code' &&
        !/otp|code|captcha|search|recherch/i.test(e.name + ' ' + e.id + ' ' + e.placeholder);
    });
    var pw = pws[0];
    if (pw) {
      // Un autre passage a pu l'envoyer entre-temps.
      if (auto && (pw.value || mark())) return stop();
      var user = texts.filter(function (e) { return e.compareDocumentPosition(pw) & 4; }).pop();
      if (user && user.value !== u) { if (auto && user.value) return stop(); set(user, u); }
      if (!p) return stop();
      set(pw, p);
      mark('1');
      p = u = '';
      // Laisse la page activer son bouton.
      setTimeout(function () { go(pw); }, 150);
      return true;
    }
    // Session déjà ouverte : un champ quelconque du bureau du NAS n'est pas un identifiant.
    var name = texts.filter(function (e) {
      return e.autocomplete === 'username' ||
        /user|login|account|ident|compte|utilisateur/i.test(e.name + ' ' + e.id + ' ' + e.placeholder + ' ' + e.getAttribute('aria-label'));
    })[0];
    if (!name) return false;
    if (asked === name) {
      // Le bouton n'a rien fait : essai avec la touche Entrée.
      if (++waited === 8) { how = 'entree'; go(name); }
      return waited > 40 ? stop() : true;
    }
    if (!u || (auto && name.value && name.value !== u)) return stop();
    if (name.value !== u) set(name, u);
    asked = name;
    setTimeout(function () { if (u) go(name); }, 150);
    return true;
  }
  (function loop() {
    if (location.origin !== home || ++tries > 100) return stop();
    docs(window, []).some(step);
    if (p || u) setTimeout(loop, 300);
  })();
})();
