// Progressive enhancement only. Without this file every note, definition and command is still on the page.
(() => {
  const $ = (s, r = document) => r.querySelector(s),
    $$ = (s, r = document) => [...r.querySelectorAll(s)];

  // Example. What you know at the start decides which stages run. The copy for each case
  // is in the page, marked data-when. "disputed" is the case shown without JavaScript.
  const cases = {
    known: {
      skips: ["cause", "dispute", "review"],
      shape:
        "One worker reproduces it, fixes it and delivers it. Three fields stay fallow. Open one to see why.",
    },
    unknown: {
      skips: ["dispute"],
      shape:
        "A lead investigates, one worker builds on the answer and a reviewer checks it. One field stays fallow. Open it to see why.",
    },
    disputed: {
      skips: [],
      shape:
        "A lead investigates, two peers settle the risky question, one worker builds and a reviewer checks it.",
    },
  };
  const notes = $$(".note"),
    places = $$(".map [data-place]"),
    order = notes.map((n) => n.id);
  const stacked = matchMedia("(max-width:820px)"); // same width as the one-column layout in site.css
  let current = "agree",
    situation = "disputed";

  notes.forEach((n) =>
    n.insertAdjacentHTML(
      "beforeend",
      '<p class="along"><a class="prev"></a><a class="nxt"></a></p>',
    ),
  );

  // Previous and next follow the stages that run in this case, also from a skipped one.
  const point = (link, id, text) => {
    link.hidden = !id;
    if (!id) return;
    link.href = "#" + id;
    link.dataset.place = id;
    link.innerHTML = text(document.getElementById(id).dataset.name);
  };
  const connect = (note) => {
    const runs = (id) => !cases[situation].skips.includes(id),
      at = order.indexOf(note.id);
    point(
      $(".prev", note),
      order.slice(0, at).filter(runs).pop(),
      (name) => `<span aria-hidden="true">←</span> ${name}`,
    );
    point(
      $(".nxt", note),
      order.slice(at + 1).find(runs),
      (name) => `${name} <span aria-hidden="true">→</span>`,
    );
  };

  // An embedded preview may refuse history changes. The example works without them.
  const remember = (id) => {
    try {
      history.replaceState(null, "", "#" + id);
    } catch {}
  };

  const show = (id, { focus = false, reveal = focus, hash = true } = {}) => {
    const note = document.getElementById(id);
    if (!notes.includes(note)) return false;
    current = id;
    notes.forEach((n) => n.classList.toggle("on", n === note));
    places.forEach((p) =>
      p.dataset.place === id
        ? p.setAttribute("aria-current", "true")
        : p.removeAttribute("aria-current"),
    );
    connect(note);
    if (hash) remember(id);
    if (focus)
      $$("h3", note)
        .find((h) => !h.closest("[hidden]"))
        .focus({ preventScroll: true });
    if (reveal) {
      const top = note.getBoundingClientRect().top;
      if (top < -4 || top > innerHeight * (stacked.matches ? 0.2 : 0.6)) note.scrollIntoView();
    }
    return true;
  };

  const settle = (name) => {
    situation = name;
    $$("[data-when]").forEach((e) => {
      e.hidden = !e.dataset.when.split(" ").includes(name);
    });
    places.forEach((p) => {
      const skipped = cases[name].skips.includes(p.dataset.place);
      p.classList.toggle("fallow", skipped);
      if (skipped)
        p.setAttribute(
          "aria-label",
          document.getElementById(p.dataset.place).dataset.name + ", left fallow",
        );
      else p.removeAttribute("aria-label");
    });
    $(".shape").textContent = cases[name].shape;
    show(current, { hash: false });
  };
  $(".what-if").hidden = false;
  $$(".what-if input").forEach((i) => i.addEventListener("change", () => settle(i.value)));
  $$(".switch").forEach((b) =>
    b.addEventListener("click", () => {
      $(`.what-if [value=${b.dataset.case}]`).checked = true;
      settle(b.dataset.case);
      show(current, { focus: true });
    }),
  );

  // Skill sentence
  const defs = $$(".def"),
    terms = $$(".term");
  const define = (id) => {
    if (!document.getElementById("skill-" + id)) return false;
    defs.forEach((d) => d.classList.toggle("on", d.id === "skill-" + id));
    terms.forEach((t) =>
      t.dataset.skill === id
        ? t.setAttribute("aria-current", "true")
        : t.removeAttribute("aria-current"),
    );
    return true;
  };
  $(".defs").setAttribute("aria-live", "polite");

  document.addEventListener("click", (e) => {
    const a = e.target.closest("a[data-place],a[data-skill],.back a");
    if (!a || e.metaKey || e.ctrlKey || e.shiftKey) return;
    if (a.dataset.place) {
      e.preventDefault();
      // Beside the map, focus stays on it for browsing. Below the map, it moves to the note.
      show(a.dataset.place, { focus: !a.closest(".map") || stacked.matches, reveal: true });
    } else if (a.dataset.skill) {
      if (define(a.dataset.skill) && a.matches(".term")) e.preventDefault(); // links in notes keep travelling to the sentence
    } else {
      e.preventDefault();
      $(".mapwrap").scrollIntoView();
      places.find((p) => p.dataset.place === current)?.focus({ preventScroll: true });
    }
  });
  const arrive = (focus) => {
    const id = location.hash.slice(1);
    if (id.startsWith("skill-")) define(id.slice(6));
    else if (show(id, { focus, reveal: false, hash: false }))
      document.getElementById(id).scrollIntoView();
  };
  addEventListener("hashchange", () => arrive(true));
  settle($(".what-if input:checked")?.value || "disputed");
  define("orchestrate");
  document.documentElement.classList.add("js");
  arrive(false);

  // Copy, with a fallback for file:// and older browsers
  const status = $(".status");
  const legacy = (node) => {
    const range = document.createRange(),
      sel = getSelection();
    range.selectNodeContents(node);
    sel.removeAllRanges();
    sel.addRange(range);
    let ok = false;
    try {
      ok = document.execCommand("copy");
    } catch {}
    if (ok) sel.removeAllRanges();
    return ok;
  };
  $$(".copy").forEach((b) => {
    b.hidden = false;
    b.setAttribute("aria-label", "Copy " + b.previousElementSibling.getAttribute("aria-label"));
    b.addEventListener("click", async () => {
      const node = document.getElementById(b.dataset.copy);
      let ok = false;
      try {
        await navigator.clipboard.writeText(node.textContent);
        ok = true;
      } catch {
        ok = legacy(node);
      }
      b.textContent = ok ? "Copied" : "Selected. Press Ctrl or Command and C";
      b.classList.toggle("done", ok);
      status.textContent = ok
        ? "Copied. Paste it into a terminal."
        : "Your browser blocked copying. The commands are selected.";
      clearTimeout(b.t);
      b.t = setTimeout(() => {
        b.textContent = "Copy";
        b.classList.remove("done");
        status.textContent = "";
      }, 4000);
    });
  });
})();
