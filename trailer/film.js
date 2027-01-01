// The film itself. 120 beats a minute: a beat is half a second, and what matters falls on one.
// Everything follows from the time, so any picture can be drawn alone, in any order.
const T = gsap.timeline({ paused: true, defaults: { ease: "power3.out", duration: 0.6 } });
const stage = document.getElementById("stage");
const cues = [];
const cue = (name, t, gain = 1) => cues.push({ name, t: +t.toFixed(3), gain });
/// What is drawn by hand from the time, after the timeline has moved.
const painters = [];

// MARK: Scenes

function scene(look) {
  const s = el(`scene ${look}`, "", stage);
  s.cam = el("cam", "", s);
  gsap.set(s.cam, { transformPerspective: 2400, transformOrigin: "960px 540px" });
  return s;
}
const show = (s, t) => T.set(s, { visibility: "visible" }, t);
const hide = (s, t) => T.set(s, { visibility: "hidden" }, t);

/// The tag of the icon, around its hole, as [x, y] points. `v` places the middle of its body.
function tagPath(v) {
  const p = [], arc = (cx, cy, r, a, b, n) => {
    for (let i = 0; i <= n; i++) {
      const g = (a + ((b - a) * i) / n) * Math.PI / 180;
      p.push([cx + r * Math.cos(g), cy + r * Math.sin(g)]);
    }
  };
  arc(80, -10, 46, -90, 0, 12); arc(80, 194, 46, 0, 90, 12); arc(-80, 194, 46, 90, 180, 12); arc(-80, -10, 46, 180, 270, 12);
  const hole = p.length;
  arc(0, 0, 39, 0, 360, 36);
  const c = Math.cos(v.r * Math.PI / 180) * v.s, s = Math.sin(v.r * Math.PI / 180) * v.s;
  const at = p.map(([x, y]) => `${(v.x + x * c - (y - 145) * s).toFixed(2)} ${(v.y + x * s + (y - 145) * c).toFixed(2)}`);
  return `path(evenodd,"M${at.slice(0, hole).join("L")}ZM${at.slice(hole).join("L")}Z")`;
}

/// The next scene comes in through a tag that grows until it is the whole picture.
function wipe(from, to, t, start = {}) {
  const v = { x: 1500, y: 1400, s: 0.6, r: 50, ...start }, d = 0.95;
  T.to(v, { x: 960, y: 540, r: 0, duration: d, ease: "power2.inOut" }, t);
  T.to(v, { s: 8.8, duration: d, ease: "power3.in" }, t);
  show(to, t);
  hide(from, t + d + 0.05);
  painters.push(now => {
    to.style.clipPath = now < t || now >= t + d ? "none" : tagPath(v);
  });
  cue("whoosh", t + d * 0.72);
}

const sayIn = (s, t, step = 0.06) => T.to(s.words, { y: 0, duration: 0.75, ease: "expo.out", stagger: step }, t);
const sayOut = (s, t) => T.to(s.words, { y: -1.4 * parseFloat(getComputedStyle(s).fontSize), duration: 0.32, ease: "power3.in", stagger: 0.02 }, t);

function press(k, t, gain = 1) {
  const light = k.parentNode.classList.contains("light");
  const at = (y, blur) => light ? `inset 0 2px 0 #fff, 0 ${y}px 0 #b4bbc8, 0 ${blur}px ${blur * 1.4}px #0b0c0f40`
    : `inset 0 2px 0 #ffffff30, 0 ${y}px 0 #0b0c0f, 0 ${blur}px ${blur * 1.4}px #0b0c0f55`;
  T.fromTo(k, { y: 0, boxShadow: at(9, 22) }, { y: 8, boxShadow: at(1, 6), duration: 0.06, ease: "power2.in", immediateRender: false }, t - 0.05);
  T.to(k, { y: 0, boxShadow: at(9, 22), duration: 0.28, ease: "back.out(2.5)" }, t + 0.09);
  cue("key", t, gain);
}
const keysIn = (k, t) => T.fromTo(k, { opacity: 0, y: 60 }, { opacity: 1, y: 0, duration: 0.5, ease: "back.out(1.6)" }, t);
const keysOut = (k, t) => T.to(k, { opacity: 0, y: 40, duration: 0.25, ease: "power2.in" }, t);

/// Moves the camera until (x, y) is in the middle.
const look = (s, x, y, scale, t, duration = 0.9, ease = "power3.inOut") =>
  T.to(s.cam, { x: (960 - x) * scale, y: (540 - y) * scale, scale, duration, ease }, t);

/// Never quite still.
const drift = (s, t, d, y = 0) => T.fromTo(s.cam, { scale: 1, y: 0 }, { scale: 1.03, y, duration: d, ease: "none", immediateRender: false }, t);

// MARK: The panel

const S = 1.75, PANEL = [1115, 110], PREVIEW = [625, 110];
const place = (e, [x, y], scale = S) => gsap.set(e, { x, y, scale, transformOrigin: "0 0" });

/// It grows from the icon in the menu bar, 360 points from its left edge.
const small = k => ({ scale: S * k, x: PANEL[0] + 360 * S * (1 - k), y: PANEL[1] - 10 });
function open(p, t) {
  T.fromTo(p, { opacity: 0 }, { opacity: 1, duration: 0.12, ease: "none" }, t);
  T.fromTo(p, { ...small(0.7), rotationX: -38, transformPerspective: 1600 },
    { scale: S, x: PANEL[0], y: PANEL[1], rotationX: 0, duration: 0.6, ease: "back.out(1.5)" }, t);
  cue("open", t);
}
const shut = (p, t) => T.to(p, { opacity: 0, ...small(0.8), duration: 0.22, ease: "power2.in" }, t);
function number(p, ids, t) {
  ids.forEach((id, i) => T.set(p.rows[id].querySelector(".k"), { innerHTML: "⌘" + (i + 1) }, t));
}
function select(r, t, on = true) {
  T.set(r.querySelector(".on"), { opacity: on ? 1 : 0 }, t);
  T.set(r.querySelectorAll(".t,.s,.k"), { color: on ? "#fff" : "" }, t);
}
/// Only the colour of the panel comes back with an empty one, so the rows say which.
function choose(p, ids, times, colors, end) {
  ids.forEach((id, i) => {
    const r = p.rows[id], off = times[i + 1] ?? end;
    select(r, times[i]);
    if (off) {
      T.set(r.querySelector(".on"), { opacity: 0 }, off);
      T.set(r.querySelector(".t"), { color: colors[0] }, off);
      T.set(r.querySelectorAll(".s,.k"), { color: colors[1] }, off);
    }
    cue("tick", times[i]);
  });
}
const DARK = ["#e9e9e9", "#a0a0a0"], BRIGHT = ["#333", "#6a6a6a"];

function type(p, text, t, step) {
  const letters = [...text].map(c => {
    const s = document.createElement("span");
    s.textContent = c;
    s.style.display = "none";
    p.field.querySelector(".txt").append(s);
    return s;
  });
  T.set(p.field.querySelector(".hint"), { opacity: 0 }, t);
  letters.forEach((l, i) => {
    T.set(l, { display: "inline" }, t + i * step);
    cue("type", t + i * step);
  });
}

// MARK: The icon, taken apart

const icon = await fetch("../assets/icon.svg").then(r => r.text());

/// The carabiner opens its gate, takes the tags and swings. The names inside each icon are its
/// own: with the same ones, a second icon would use the clips of the first, and those of a hidden
/// scene cut everything away. Then the ring lies on the tag instead of going through its hole.
let rigs = 0;
function rig(parent, size) {
  const own = `icon${++rigs}-`, mine = icon.replace(/\bid="/g, `id="${own}`).replace(/url\(#/g, `url(#${own}`);
  const box = el("abs", mine, parent), svg = box.querySelector("svg"), ns = "http://www.w3.org/2000/svg";
  svg.setAttribute("width", size);
  svg.setAttribute("height", size);
  svg.style.overflow = "visible";
  const [, under, edge, clipped] = svg.children;
  clipped.removeAttribute("clip-path");
  const [tile, shade, left, right, front, ring, over, rim] = clipped.children;
  // Only the tags may hang out of the tile. Its light edge stays inside, as in the icon.
  rim.setAttribute("clip-path", `url(#${own}tile)`);
  const body = document.createElementNS(ns, "g");
  tile.after(body);
  body.append(shade, left, right, front, ring, over);
  const gate = document.createElementNS(ns, "g"), bars = [...ring.children].filter(c => c.getAttribute("d")?.startsWith("M148.7 -135.6L"));
  bars[0].before(gate);
  gate.append(...bars);
  const v = { gate: 0, tile: 0, l: 0, r: 0, f: 0 };
  const swings = [];
  painters.push(now => {
    const sum = (speed, calm, part) => swings.reduce((a, [t, force]) => {
      const d = now - t;
      return d < 0 ? a : a + force * part * Math.exp(-calm * d) * Math.sin(speed * d);
    }, 0);
    const all = sum(5.2, 2.1, 1), lag = sum(7.4, 2.3, -1.3);
    body.setAttribute("transform", `rotate(${all} 512 192)`);
    const hang = (g, a, k) => {
      g.setAttribute("transform", `translate(512 614.1) rotate(${a + lag * (1 + Math.abs(a) / 60)}) scale(${Math.max(k, 0.001)})`);
      g.style.opacity = Math.min(1, k * 3);
    };
    hang(left, -23 * v.l, v.l);
    hang(right, 23 * v.r, v.r);
    hang(front, 0, v.f);
    hang(over, 0, v.f);
    gate.setAttribute("transform", `rotate(${-34 * v.gate} 109.1 169.2)`);
    for (const e of [under, edge, tile, rim]) e.style.opacity = v.tile;
  });
  box.v = v;
  box.swing = (t, force) => swings.push([t, force]);
  return box;
}

// MARK: 1. You copy all day, and the icon

const one = scene("paper");
{
  T.set(one, { visibility: "visible" }, 0);
  const day = say(WORDS.day, 0, 330, 1920, one.cam, 150), last = say(WORDS.last, 0, 330, 1920, one.cam, LANG === "it" ? 140 : 150);
  day.style.textAlign = last.style.textAlign = "center";
  const k = px(keys(["⌘", "C"], one.cam), { left: 849, top: 560 }), v = px(el("key", "V"), { position: "absolute", left: "118px", top: 0, opacity: 0 });
  k.append(v);
  T.to(day.words, { y: 0, duration: 0.7, ease: "expo.out", stagger: 0.07 }, 0.05);
  keysIn(k, 0.1);
  const places = [["lunch", 470, 200, -7, 0.5], ["link", 1440, 190, 5, 1], ["color", 250, 640, 8, 1.5], ["ticket", 1610, 640, -6, 2],
    ["git", 560, 900, -4, 2.25], ["file", 1240, 925, 4, 2.5], ["name", 905, 145, 3, 2.75], ["code", 960, 800, -3, 3]];
  const tags = places.map(([id, x, y, r, t], i) => {
    const g = tag(TAGS[id], one.cam);
    T.fromTo(g, { x, y: y - 50, rotation: r * 3, scale: 1.7, opacity: 0 }, { x, y, rotation: r, scale: 1, opacity: 1, duration: 0.38, ease: "back.out(1.7)" }, t - 0.06);
    press(k.children[0], t, 0.8);
    press(k.children[1], t, 0.8);
    cue("tag" + (i % 5), t);
    return g;
  });
  // All but the last one fall.
  sayOut(day, 3.3);
  sayIn(last, 3.5);
  T.to(k.children[1], { opacity: 0, rotationX: 90, duration: 0.15, ease: "power1.in" }, 3.35);
  T.fromTo(v, { opacity: 0, rotationX: -90 }, { opacity: 1, rotationX: 0, duration: 0.2 }, 3.5);
  press(k.children[0], 4);
  press(v, 4);
  tags.slice(0, 7).forEach((g, i) => {
    const t = 3.45 + [0.1, 0, 0.22, 0.06, 0.16, 0.28, 0.12][i];
    T.to(g, { y: 1420, rotation: `+=${i % 2 ? 50 : -46}`, duration: 0.75, ease: "power2.in" }, t);
  });
  cue("fall", 3.5);
  T.to(tags[7], { scale: 1.12, duration: 0.12, ease: "power2.out" }, 3.95);
  T.to(tags[7], { scale: 1, duration: 0.4, ease: "back.out(3)" }, 4.07);
  sayOut(last, 4.85);
  keysOut(k, 4.85);

  // The carabiner takes them back.
  const r = rig(one.cam, 1100);
  T.fromTo(r, { x: 410, y: -1150 }, { x: 410, y: -30, duration: 0.75, ease: "back.out(1.1)" }, 4.75);
  r.swing(5.05, 9);
  T.to(r.v, { gate: 1, duration: 0.2 }, 5.3);
  cue("gate", 5.32);
  [6, 0, 3, 1, 4, 2, 5, 7].forEach((n, i) => {
    const g = tags[n], t = 5.3 + i * 0.09;
    if (n < 7) T.set(g, { x: 200 + ((n * 677) % 1500), y: 1350, rotation: (n % 2 ? 1 : -1) * 30 }, t - 0.02);
    T.to(g, { x: 960, duration: 0.55, ease: "power2.in" }, t);
    T.to(g, { y: 640, scale: 0.2, rotation: 0, duration: 0.55, ease: "power1.in" }, t);
    T.set(g, { opacity: 0 }, t + 0.55);
    cue("tag" + (i % 5), t + 0.5, 0.5);
  });
  T.to(r.v, { l: 1, duration: 0.4, ease: "back.out(2)" }, 5.85);
  T.to(r.v, { r: 1, duration: 0.4, ease: "back.out(2)" }, 6.05);
  T.to(r.v, { f: 1, duration: 0.45, ease: "back.out(1.8)" }, 6.3);
  T.to(r.v, { gate: 0, duration: 0.1, ease: "power2.in" }, 6.42);
  cue("latch", 6.5);
  r.swing(5.9, 3);
  r.swing(6.5, -7);
  // It becomes the icon, and says its name.
  T.to(r.v, { tile: 1, duration: 0.5, ease: "power1.inOut" }, 6.95);
  T.set(r, { transformOrigin: "550px 550px" }, 0);
  T.to(r, { x: 455 - 550, y: 540 - 550, scale: 0.47, duration: 0.8, ease: "power4.inOut" }, 6.85);
  const name = say("Copylatch", 760, 375, 1200, one.cam, 214), line = say(WORDS.tagline, 772, 610, 1100, one.cam, 50);
  line.style.fontWeight = 500;
  line.style.letterSpacing = "-.01em";
  sayIn(name, 7.3);
  sayIn(line, 7.5, 0.04);
  cue("chord", 7.5);
  drift(one, 7.6, 2.4);
}

// MARK: 2. The panel

const SECTIONS = [[WORDS.pinned, ["team"]], [WORDS.today, ["link", "color", "ticket", "file", "git"]]];
const facts = (name, more = []) => [[WORDS.app, name], [WORDS.copied, WORDS.when], ...more];

function loops(s, color, opacity) {
  // The ring of the icon, as big as a wallpaper.
  s.cam.insertAdjacentHTML("beforeend", `<svg class="loops" viewBox="0 0 1920 1080" style="overflow:visible"><g fill="none" stroke="${color}" stroke-opacity="${opacity}" stroke-width="150" stroke-linecap="round" transform="translate(760 640) rotate(38) scale(2.1)">
    <path d="M148.7 -135.6A150 150 0 1 0 -148.7 -135.6L-109.1 169.2A110 110 0 0 0 109.1 169.2"/></g></svg>`);
}

const two = scene("orange");
{
  loops(two, "#fff", 0.1);
  const bar = menubar(two.cam);
  wipe(one, two, 9, { x: 960 - 505 * 1.0175, y: 540 + (759 - 512) * 0.505 * 1.0175, s: 0.505 * 1.0175, r: 0 });
  const k = px(keys(["⇧", "⌘", "C"], two.cam), { left: 80, top: 640 });
  T.fromTo(k.children, { opacity: 0, y: 80 }, { opacity: 1, y: 0, duration: 0.5, ease: "back.out(1.6)", stagger: 0.05 }, 9.75);
  T.set(k, { scale: 1.35, transformOrigin: "0 0" }, 0);
  [10.25, 10.5, 10.75].forEach((t, i) => press(k.children[i], t));
  const p = panel("dark", SECTIONS, HINTS, two.cam);
  place(p, PANEL);
  open(p, 10.78);
  T.from(Object.values(p.rows), { opacity: 0, y: 26, duration: 0.45, stagger: 0.04 }, 10.86);
  T.fromTo(two.cam, { rotationY: 0, rotationX: 0 }, { rotationY: -9, rotationX: 4, duration: 0.8, ease: "power2.inOut" }, 10.3);
  T.to(two.cam, { rotationY: 0, rotationX: 0, duration: 3.6, ease: "power1.inOut" }, 11.2);

  const text = (s, size = 12) => `<div style="padding:4px 6px;font-size:${size}px;line-height:16px">${s}</div>`;
  const pages = {
    team: preview("dark", text(WORDS.team), 26, facts(WORDS.notes), [WORDS.bPin, WORDS.bEdit], two.cam),
    link: preview("dark", text("https://example.com/articles/clipboard"), 26, facts("Safari"), [WORDS.bPin, WORDS.bOpen], two.cam),
    color: preview("dark", `<div style="height:96px;border-radius:8px;background:#ff8800"></div><div style="padding-top:8px;font-size:12px">#FF8800</div>`, 122, facts(WORDS.notes), [WORDS.bPin, WORDS.bEdit], two.cam),
    ticket: preview("dark", `<div style="transform:scale(.6526);transform-origin:0 0">${ticket()}</div>`, 140, facts("Mail", [[WORDS.dims, "760 × 428"], [WORDS.size, "44 KB"]]), [WORDS.bPin, WORDS.bSave, WORDS.bText], two.cam),
    file: preview("dark", text(WORDS.report), 26, facts("Finder"), [WORDS.bPin], two.cam),
  };
  const ids = Object.keys(pages), times = [11.5, 12.25, 13, 13.75, 14.5], end = 16.5;
  choose(p, ids, times, DARK);
  const every = say(WORDS.every, 80, 250, 520, two.cam, 128);
  sayIn(every, 11.4);
  ids.forEach((id, i) => {
    const e = pages[id], t = times[i], off = times[i + 1] ?? end;
    place(e, PREVIEW);
    gsap.set(e, { opacity: 0 });
    T.set(e, { opacity: 1 }, t);
    if (i === 0) T.from(e, { x: PREVIEW[0] + 60, duration: 0.4 }, t);
    if (i < 4) T.set(e, { opacity: 0 }, off);
    const w = say(WORDS.kinds[i], 80, 378, 540, two.cam, LANG === "it" ? 112 : 128);
    w.style.color = "#fff";
    T.to(w.words, { y: 0, duration: 0.35, ease: "expo.out" }, t);
    if (i < 4) T.to(w.words, { y: -190, duration: 0.18, ease: "power2.in" }, off - 0.14);
  });
}

// MARK: 3. A picture by its words

const three = scene("ink");
{
  loops(three, "#fff", 0.035);
  const bar = menubar(three.cam);
  wipe(two, three, 15.4, { x: 1500, y: 1500, r: 45 });
  const p = panel("bright", SECTIONS, HINTS, three.cam), rows = Object.values(p.rows);
  place(p, PANEL);
  const find = say(WORDS.find, 80, LANG === "it" ? 150 : 190, 520, three.cam, LANG === "it" ? 76 : 84);
  sayIn(find, 16.1, 0.05);

  // The list keeps what has the letters typed so far, as the app does.
  const hay = id => (id === "ticket" ? WORDS.ticket.join(" ") : CLIPS[id].t).toLowerCase(), t0 = 16.75, step = 0.125;
  type(p, WORDS.query, t0, step);
  const alive = new Set(rows.map(r => r.id_));
  [...WORDS.query].forEach((_, i) => {
    const q = WORDS.query.slice(0, i + 1), t = t0 + i * step;
    let y = 96;
    number(p, rows.map(r => r.id_).filter(id => hay(id).includes(q)), t);
    if (!hay("team").includes(q)) T.to(p.sects[WORDS.pinned], { opacity: 0, duration: 0.1 }, t), T.to(p.sects[WORDS.today], { y: 79 - parseFloat(p.sects[WORDS.today].style.top), duration: 0.22 }, t);
    for (const r of rows) {
      if (hay(r.id_).includes(q)) {
        T.to(r, { y: y - r.y0, duration: 0.22, overwrite: false }, t);
        y += 38;
      } else if (alive.delete(r.id_)) T.to(r, { opacity: 0, duration: 0.1 }, t);
    }
  });
  const t1 = 18;
  select(p.rows.ticket, t1);
  cue("tick", t1);
  const page = preview("bright", `<div style="transform:scale(.6526);transform-origin:0 0">${ticket()}</div>`, 140,
    facts("Mail", [[WORDS.dims, "760 × 428"], [WORDS.size, "44 KB"]]), [WORDS.bPin, WORDS.bSave, WORDS.bText], three.cam);
  place(page, PREVIEW);
  T.fromTo(page, { opacity: 0, x: PREVIEW[0] + 60 }, { opacity: 1, x: PREVIEW[0], duration: 0.4 }, t1);

  // Closer: these are the words that were read.
  look(three, 863, 262, 2.35, 18.3);
  cue("zoom", 18.35);
  const pic = page.querySelector(".ticket");
  const boxes = [...pic.children].filter(c => c.tagName === "SPAN").map(s => {
    const b = px(el("", "", pic), { left: s.offsetLeft - 5, top: s.offsetTop - 2, width: s.offsetWidth + 10, height: s.offsetHeight + 4, borderRadius: "5px", boxShadow: "inset 0 0 0 1.5px #0071ee", background: "#0071ee1f", opacity: 0 });
    b.word = s;
    return b;
  });
  boxes.sort((a, b) => a.offsetTop - b.offsetTop || a.offsetLeft - b.offsetLeft).forEach((b, i) => {
    T.fromTo(b, { opacity: 0, scale: 1.25 }, { opacity: 1, scale: 1, duration: 0.25 }, 18.85 + i * 0.045);
    cue("scan" + (i % 3), 18.85 + i * 0.045);
    if (!b.word.classList.contains("n1")) T.to(b, { opacity: 0, duration: 0.3 }, 19.5);
    else T.to(b, { boxShadow: "inset 0 0 0 1.5px #f4691f", background: "#ff8f4266", scale: 1.12, duration: 0.3, ease: "back.out(3)" }, 19.5);
  });
  cue("found", 19.5);

  // And it goes where it is needed.
  look(three, 960, 540, 1, 20.1, 0.8);
  sayOut(find, 19.9);
  const flying = gsap.set(el("abs", ticket(), three.cam), { x: PREVIEW[0] + 21, y: PREVIEW[1] + 21, scale: 0.6526 * S, opacity: 0 }).targets()[0];
  px(flying.firstChild, { borderRadius: "14px", boxShadow: "0 24px 50px #0b0c0f59, 0 0 0 1px #0000000f" });
  const enter = px(keys(["↩"], three.cam, true), { left: 80, top: 860 }), paste = px(keys(["⌘", "V"], three.cam, true), { left: 80, top: 860 });
  keysIn(enter, 20.2);
  press(enter.children[0], 20.75);
  shut(p, 20.78);
  T.to(page, { opacity: 0, duration: 0.15 }, 20.78);
  T.set(flying, { opacity: 1 }, 20.77);
  const chat = windowOf("Marco", 900, 800, three.cam);
  T.fromTo(chat, { x: 560, y: 1200, rotation: 4 }, { x: 560, y: 150, rotation: 0, duration: 0.8, ease: "expo.out" }, 20.85);
  const bubble = (text, me, y) => px(el(`bubble${me ? " me" : ""}`, text, chat), { [me ? "right" : "left"]: 34, top: y });
  bubble(WORDS.hurry, false, 100);
  bubble(WORDS.ask, false, 178);
  const sent = px(el("", ticket(), chat), { position: "absolute", right: "34px", top: "270px", width: "520px", height: "293px", borderRadius: "28px", overflow: "hidden", opacity: 0 });
  gsap.set(sent.firstChild, { scale: 520 / 380 });
  px(el("", "", chat), { position: "absolute", left: "34px", right: "34px", bottom: "26px", height: "66px", borderRadius: "33px", boxShadow: "inset 0 0 0 2px #dcdde2" });
  three.cam.append(flying);
  T.to(flying, { x: 610, y: 560, scale: 1.0, rotation: -7, duration: 0.7, ease: "power3.inOut" }, 20.8);
  keysOut(enter, 21.05);
  keysIn(paste, 21.15);
  press(paste.children[0], 21.75);
  press(paste.children[1], 21.75);
  T.to(flying, { x: 560 + 900 - 34 - 520, y: 150 + 270, scale: 520 / 380, rotation: 0, duration: 0.24, ease: "power3.in" }, 21.76);
  T.set(sent, { opacity: 1 }, 22);
  T.set(flying, { opacity: 0 }, 22);
  T.fromTo(sent, { scale: 1.04 }, { scale: 1, duration: 0.4, ease: "back.out(3)", transformOrigin: "100% 50%" }, 22);
  cue("paste0", 22);
  const reply = bubble(WORDS.reply, true, 586);
  T.fromTo(reply, { scale: 0, opacity: 0 }, { scale: 1, opacity: 1, duration: 0.4, ease: "back.out(1.8)" }, 22.5);
  cue("pop", 22.5);
}

// MARK: 4. Collect, then paste in order

/// The number by the icon in the menu bar, from `steps` of [time, text].
function counter(bar, steps) {
  px(bar.count, { left: "auto", right: 1920 - 1470 });
  painters.push(now => (bar.count.textContent = steps.reduce((a, [t, n]) => (now >= t ? n : a), "")));
}
const blink = (bar, t) => T.fromTo(bar.icon, { scale: 1 }, { scale: 1.3, duration: 0.1, yoyo: true, repeat: 1, immediateRender: false }, t);

/// The menu of the icon. `lines` are [symbol, words], or nothing for a line between them.
function menu(lines, parent) {
  const m = el("menu", lines.map(l => (l ? `<div class="item">${sym(l[0], 12, 4, 14, 14)}${l[1]}${l[2] ? "<u>›</u>" : ""}</div>` : "<hr>")).join(""), parent);
  m.items = m.querySelectorAll(".item");
  gsap.set(m, { x: 1470, y: 58, scale: 1.55, transformOrigin: "0 0", opacity: 0 });
  return m;
}
const MENU = [["doc.badge.plus", WORDS.mNew], ["square.stack", WORDS.mCollect], ["list.clipboard", WORDS.mOpen], ["pause.circle", WORDS.mPause, true],
  ["clock.arrow.circlepath", WORDS.mLast, true], ["trash", WORDS.mClear], null, ["info.circle", WORDS.mAbout], ["arrow.triangle.2.circlepath", WORDS.mUpdate], ["gear", WORDS.mSettings], null, ["xmark.rectangle", WORDS.mQuit]];
/// It opens at `t`, and the cursor chooses a line half a second later.
function pick(m, cursor, n, t) {
  const at = 58 + (m.items[n].offsetTop + 11) * 1.55;
  T.set(m, { opacity: 1 }, t);
  T.to(cursor, { x: 1640, y: at, duration: 0.4, ease: "power2.inOut" }, t + 0.08);
  T.set(m.items[n], { background: "#0071ee", color: "#fff" }, t + 0.36);
  T.to(cursor, { scale: 0.86, duration: 0.06, yoyo: true, repeat: 1, transformOrigin: "0 0" }, t + 0.58);
  T.to(m, { opacity: 0, duration: 0.12 }, t + 0.66);
  cue("tick", t);
  cue("tick", t + 0.62);
}

const chip = (text, parent) => px(el("abs chip-out", text, parent), { opacity: 0 });
/// What waits at the icon goes where the cursor of the text is, one for each ⌘V.
function pour(s, k, chips, fields, spots, times) {
  times.forEach((t, i) => {
    const g = chips[i], f = fields[i], [x, y] = spots[i], next = times[i + 1];
    press(k.children[0], t);
    press(k.children[1], t);
    T.set(g, { x: 1440, y: 0, scale: 0.12, opacity: 1 }, t);
    T.to(g, { x, duration: 0.25, ease: "power2.out" }, t + 0.01);
    T.to(g, { y, duration: 0.25, ease: "power2.in" }, t + 0.01);
    T.to(g, { scale: 1, duration: 0.25, ease: "power2.out" }, t + 0.01);
    T.to(g, { opacity: 0, duration: 0.1 }, t + 0.27);
    T.fromTo(f.querySelector(".v"), { opacity: 0, scale: 1.12, transformOrigin: "0 50%" }, { opacity: 1, scale: 1, duration: 0.3 }, t + 0.25);
    T.fromTo(f, { backgroundColor: "#ffe3d0" }, { backgroundColor: "#fbfbfd", duration: 0.7, ease: "power1.in", immediateRender: false }, t + 0.25);
    T.to(f.firstChild, { opacity: 0, duration: 0.1 }, t + 0.32);
    if (next) T.to(fields[i + 1].firstChild, { opacity: 1, duration: 0.1 }, t + 0.34);
    cue("paste" + i, t + 0.25);
  });
}
/// A window with its fields, still empty.
function formOf(title, heading, labels, values, [x, y, w, h], parent) {
  const win = windowOf(title, w, h, parent);
  px(el("", heading, win), { position: "absolute", left: "48px", top: "92px", font: "700 46px system-ui", letterSpacing: "-.02em" });
  win.fields = labels.map((l, i) => {
    const top = 172 + i * 130;
    px(el("", l, win), { position: "absolute", left: "50px", top, font: "500 24px/30px system-ui", color: "#6b6f7a" });
    return px(el("input", `<div class="ring"></div><span class="v" style="display:inline-block;opacity:0">${values[i]}</span>`, win), { top: top + 38 });
  });
  win.spots = labels.map((_, i) => [x + 48, y + 172 + i * 130 + 38]);
  return win;
}

const four = scene("paper");
{
  loops(four, "#16181d", 0.035);
  const bar = menubar(four.cam);
  bar.style.setProperty("--bar", "#ffffffb0");
  wipe(three, four, 23.5, { x: 400, y: 1500, r: -45 });
  const size = LANG === "it" ? 116 : 124, a = say(WORDS.collect, 80, 230, 600, four.cam, size), b = say(WORDS.order, 80, 230, 620, four.cam, size);
  sayIn(a, 24.2);

  // Three places to copy from.
  const from = WORDS.trip.map(([label, value, title, line], i) => {
    const x = [760, 1010, 800][i], y = [140, 420, 700][i], w = px(windowOf(title, 720, 250, four.cam), {});
    px(el("", line, w), { position: "absolute", left: "36px", top: "88px", font: "500 26px/34px system-ui", color: "#6b6f7a" });
    w.mark = px(el("", `<i></i><span>${value}</span>`, w), { position: "absolute", left: "28px", top: "138px", padding: "6px 10px", font: "700 42px/52px system-ui", letterSpacing: "-.02em" });
    px(w.mark.firstChild, { position: "absolute", inset: 0, borderRadius: "6px", background: "#b3d7ff", transformOrigin: "0 50%" });
    px(w.mark.lastChild, { position: "relative" });
    T.fromTo(w, { x, y: 1180, rotation: [-3, 3, -2][i] }, { x, y, rotation: 0, duration: 0.7, ease: "expo.out" }, 24.85 + i * 0.1);
    T.to(w, { y: 1250, rotation: [-5, 4, -4][i], duration: 0.45, ease: "power2.in" }, 27.72 + i * 0.05);
    w.at = [x + 28, y + 138];
    return w;
  });
  const copy = px(keys(["⌘", "C"], four.cam), { left: 80, top: 690 }), paste = px(keys(["⌘", "V"], four.cam), { left: 80, top: 690 });
  gsap.set([copy, paste], { scale: 1.35, transformOrigin: "0 0" });
  keysIn(copy, 25);
  const chips = WORDS.trip.map(([, value]) => chip(value, four.cam));
  [25.5, 26.125, 26.75].forEach((t, i) => {
    const [x, y] = from[i].at, g = chips[i];
    T.fromTo(from[i].mark.firstChild, { scaleX: 0 }, { scaleX: 1, duration: 0.25, ease: "power2.inOut" }, t - 0.3);
    press(copy.children[0], t);
    press(copy.children[1], t);
    T.set(g, { x, y, scale: 1, opacity: 1 }, t + 0.03);
    T.to(g, { x: 1470, duration: 0.36, ease: "power1.in" }, t + 0.06);
    T.to(g, { y: -6, scale: 0.12, duration: 0.36, ease: "power2.in" }, t + 0.06);
    T.set(g, { opacity: 0 }, t + 0.42);
    blink(bar, t + 0.4);
    cue("pick" + i, t);
  });
  keysOut(copy, 27.15);
  counter(bar, [[24.66, "+0"], [25.92, "+1"], [26.54, "+2"], [27.17, "+3"], [27.86, "3"], [29, "2"], [29.75, "1"], [30.5, ""]]);

  // Its own menu begins it, and ends it.
  const first = menu(MENU, four.cam), then = menu([["list.number", WORDS.mOrder], ["stop.circle", WORDS.mStop], null, MENU[0], ...MENU.slice(2)], four.cam);
  const cursor = el("cursor", CURSOR, four.cam);
  T.fromTo(cursor, { x: 1300, y: 700 }, { x: 1490, y: 26, duration: 0.45, ease: "power3.inOut" }, 23.55);
  pick(first, cursor, 1, 24.02);
  T.to(cursor, { x: 1800, y: 560, duration: 0.4, ease: "power2.inOut" }, 24.8);
  T.to(cursor, { x: 1490, y: 26, duration: 0.4, ease: "power2.inOut" }, 26.8);
  pick(then, cursor, 0, 27.22);
  T.to(cursor, { x: 1980, y: 700, duration: 0.5, ease: "power2.in" }, 28);
  cue("latch", 27.86, 0.7);
  sayOut(a, 27.6);
  sayIn(b, 27.95);

  const spot = [850, 180, 940, 640], win = formOf(WORDS.plan, "Amsterdam", WORDS.trip.map(t => t[0]), WORDS.trip.map(t => t[1]), spot, four.cam);
  T.fromTo(win, { x: spot[0], y: 1200, rotation: -3 }, { x: spot[0], y: spot[1], rotation: 0, duration: 0.8, ease: "expo.out" }, 28);
  win.fields[0].firstChild.style.opacity = 1;
  four.cam.append(...chips);
  keysIn(paste, 28.35);
  pour(four, paste, chips, win.fields, win.spots, [29, 29.75, 30.5]);
  cue("done", 31);
  drift(four, 28.9, 4.3, 12);
}

// MARK: 5. One text, one line at a time

const five = scene("orange");
{
  loops(five, "#fff", 0.1);
  const bar = menubar(five.cam);
  wipe(four, five, 32.25, { x: 1500, y: 1500 });
  const p = panel("dark", [[WORDS.today, ["address", "lunch", "link", "git", "milk"]]], [`↩ ${WORDS.copy}`, `⌘P ${WORDS.pinKey}`, `⌘⌫ ${WORDS.del}`], five.cam);
  place(p, PANEL);
  const page = preview("dark", `<div style="padding:4px 6px;font-size:12px;line-height:16px">${WORDS.address.map(l => `<div class="line-of"><i></i><span>${l}</span></div>`).join("")}</div>`, 74,
    [[WORDS.app, WORDS.contacts], [WORDS.copied, WORDS.when]], [WORDS.bPin, WORDS.bEdit], five.cam);
  place(page, PREVIEW);
  const size = LANG === "it" ? 104 : 124, a = say(WORDS.whole, 80, 210, 540, five.cam, size), b = say(WORDS.lines, 80, 210, 640, five.cam, size);
  b.style.color = "#fff";
  sayIn(a, 32.95);
  select(p.rows.address, 33);
  cue("tick", 33.1);
  // The four lines, one after the other.
  page.querySelectorAll(".line-of i").forEach((l, i) => {
    T.fromTo(l, { scaleX: 0 }, { scaleX: 1, duration: 0.2, ease: "power2.out" }, 33.5 + i * 0.125);
    cue("scan" + (i % 3), 33.5 + i * 0.125);
  });
  const go = px(keys(["⌥", "↩"], five.cam), { left: 80, top: 640 }), v = px(keys(["⌘", "V"], five.cam), { left: 80, top: 690 });
  gsap.set([go, v], { scale: 1.35, transformOrigin: "0 0" });
  keysIn(go, 33.6);
  press(go.children[0], 34.25);
  press(go.children[1], 34.3);
  shut(p, 34.35);
  T.to(page, { opacity: 0, duration: 0.15 }, 34.35);
  keysOut(go, 34.55);
  sayOut(a, 34.35);
  sayIn(b, 34.7);
  const spot = [860, 100, 940, 750], win = formOf(WORDS.shop, WORDS.ship, WORDS.parts, WORDS.address, spot, five.cam);
  T.fromTo(win, { x: spot[0], y: 1200, rotation: 3 }, { x: spot[0], y: spot[1], rotation: 0, duration: 0.8, ease: "expo.out" }, 34.45);
  win.fields[0].firstChild.style.opacity = 1;
  const chips = WORDS.address.map((text, i) => {
    const g = chip(text, five.cam), t = 34.35 + i * 0.05;
    T.set(g, { x: PREVIEW[0] + 30, y: PREVIEW[1] + 20 + i * 30, scale: 0.6, opacity: 1 }, 34.35);
    T.to(g, { x: 1450, duration: 0.4, ease: "power1.in" }, t);
    T.to(g, { y: -10, scale: 0.12, duration: 0.4, ease: "power2.in" }, t);
    T.set(g, { opacity: 0 }, t + 0.4);
    return g;
  });
  blink(bar, 34.8);
  cue("latch", 34.8, 0.7);
  counter(bar, [[34.78, "4"], [35.5, "3"], [36, "2"], [36.5, "1"], [37, ""]]);
  keysIn(v, 34.9);
  pour(five, v, chips, win.fields, win.spots, [35.5, 36, 36.5, 37]);
  cue("done", 37.5);
  drift(five, 35.3, 3.9, 10);
}

// MARK: 6. The link of a QR code

const six = scene("paper");
{
  loops(six, "#16181d", 0.035);
  const bar = menubar(six.cam);
  bar.style.setProperty("--bar", "#ffffffb0");
  wipe(five, six, 38.25, { x: 300, y: 1500, r: -50 });
  const p = panel("dark", [[WORDS.today, ["poster", "lunch", "link", "git", "milk"]]], [`↩ ${WORDS.copy}`, `⌘P ${WORDS.pinKey}`, `⌘⌫ ${WORDS.del}`], six.cam);
  place(p, PANEL);
  select(p.rows.poster, 38.25);
  const page = preview("dark", `<div style="transform:scale(.6526);transform-origin:0 0">${poster()}</div>`, 186,
    [[WORDS.app, "Safari"], [WORDS.copied, WORDS.when], [WORDS.qr, "https://example.com/jazz"], [WORDS.dims, "760 × 570"], [WORDS.size, "92 KB"]],
    [WORDS.bPin, WORDS.bSave, WORDS.bText, WORDS.bLink], six.cam, 2);
  place(page, PREVIEW);
  const size = LANG === "it" ? 104 : 116, a = say(WORDS.code, 80, 210, 530, six.cam, size), b = say(WORDS.itsLink, 80, 210, 600, six.cam, size);
  sayIn(a, 38.95);
  const ring = el("ring-of", "", page.querySelector(".poster")), fact = page.querySelectorAll(".fact")[2];
  T.fromTo(ring, { opacity: 0, scale: 1.25 }, { opacity: 1, scale: 1, duration: 0.35, ease: "back.out(2)" }, 39.25);
  T.to(fact.querySelectorAll("span,b"), { color: "#ff9a57", duration: 0.2 }, 39.5);
  cue("scan0", 39.25);
  cue("found", 39.5);
  const row = page.querySelector(".btns"), link = row.lastChild, cursor = el("cursor", CURSOR, six.cam);
  const x = PREVIEW[0] + (row.offsetLeft + link.offsetLeft + link.offsetWidth * 0.5) * S, y = PREVIEW[1] + (row.offsetTop + link.offsetTop + 9) * S;
  T.fromTo(cursor, { x: 1000, y: 1150 }, { x, y, duration: 0.7, ease: "power3.inOut" }, 39.4);
  T.set(link, { background: "#0071ee", color: "#fff" }, 40.1);
  T.to(cursor, { scale: 0.86, duration: 0.06, yoyo: true, repeat: 1, transformOrigin: "0 0" }, 40.18);
  cue("pick0", 40.25);
  T.to(cursor, { x: 1980, y: 900, duration: 0.5, ease: "power2.in" }, 40.5);
  shut(p, 40.4);
  T.to(page, { opacity: 0, duration: 0.15 }, 40.4);
  sayOut(a, 40.15);
  sayIn(b, 40.5);
  const win = windowOf("", 1000, 700, six.cam);
  T.fromTo(win, { x: 800, y: 1200, rotation: 3 }, { x: 800, y: 190, rotation: 0, duration: 0.6, ease: "expo.out" }, 40.4);
  const bar2 = px(el("input", `<div class="ring" style="opacity:1"></div><span class="v" style="display:inline-block;opacity:0">https://example.com/jazz</span>`, win), { top: 92 });
  for (const [left, top, width, height] of [[48, 204, 420, 440], [508, 204, 444, 46], [508, 274, 444, 26], [508, 318, 444, 26], [508, 362, 300, 26]])
    px(el("", "", win), { position: "absolute", left, top, width, height, borderRadius: "14px", background: "#eef0f4" });
  const g = chip("https://example.com/jazz", six.cam), v = px(keys(["⌘", "V"], six.cam), { left: 80, top: 690 });
  T.set(g, { x: x - 60, y: y - 20, scale: 0.5, opacity: 1 }, 40.27);
  T.to(g, { x: 90, y: 560, scale: 1, duration: 0.45, ease: "power3.inOut" }, 40.3);
  gsap.set(v, { scale: 1.35, transformOrigin: "0 0" });
  keysIn(v, 40.45);
  press(v.children[0], 41);
  press(v.children[1], 41);
  T.to(g, { x: 848, y: 282, duration: 0.24, ease: "power3.in" }, 41.01);
  T.set(g, { opacity: 0 }, 41.26);
  T.fromTo(bar2.querySelector(".v"), { opacity: 0, scale: 1.12, transformOrigin: "0 50%" }, { opacity: 1, scale: 1, duration: 0.3 }, 41.25);
  T.fromTo(bar2, { backgroundColor: "#ffe3d0" }, { backgroundColor: "#fbfbfd", duration: 0.7, ease: "power1.in", immediateRender: false }, 41.25);
  cue("paste2", 41.25);
}

// MARK: 7. Keys, and a new Mac

const BIG = 2.05, SIDE = [965, 0];
function short(look, sections, t) {
  const s = scene(look), p = panel("dark", sections, HINTS, s.cam);
  SIDE[1] = (1080 - p.tall * BIG) / 2;
  place(p, SIDE, BIG);
  p.at = SIDE[1];
  T.fromTo(p, { rotationY: -16, x: SIDE[0] + 90, transformPerspective: 2200 }, { rotationY: 0, x: SIDE[0], duration: 1.2, ease: "power3.out" }, t + 0.35);
  drift(s, t + 0.9, 2.6);
  s.panel = p;
  return s;
}

const seven = short("ink", [[WORDS.today, ["key", "lunch", "link", "git", "milk"]]], 42);
{
  wipe(six, seven, 42, { x: 1500, y: 1500 });
  loops(seven, "#fff", 0.035);
  seven.cam.append(seven.panel);
  const p = seven.panel, r = p.rows.key, rest = ["lunch", "link", "git", "milk"].map(i => p.rows[i]);
  const a = say(WORDS.secret, 90, 330, 860, seven.cam, 150), b = say(WORDS.gone, 96, LANG === "it" ? 810 : 670, 800, seven.cam, 50);
  b.style.fontWeight = 500;
  b.style.letterSpacing = "-.01em";
  sayIn(a, 42.7);
  gsap.set(rest, { y: -38 });
  gsap.set(r, { opacity: 0 });
  // Copied in the clear, kept as dots.
  const raw = tag(`<div class="line"><img src="assets/app-terminal.png" width="62"><span style="font-family:ui-monospace,Menlo">sk-demo-8Kd2x…3f9a</span></div>`, seven.cam);
  T.fromTo(raw, { x: 1900, y: -160, rotation: 24, scale: 1 }, { x: 1420, y: p.at + 60, rotation: -3, duration: 0.55, ease: "power3.out" }, 42.6);
  T.to(raw, { scale: 0.5, x: 1330, y: p.at + 115 * BIG, rotation: 0, opacity: 0, duration: 0.24, ease: "power2.in" }, 43.23);
  number(p, ["lunch", "link", "git", "milk"], 42.25);
  number(p, ["key", "lunch", "link", "git", "milk"], 43.3);
  number(p, ["lunch", "link", "git", "milk"], 44.85);
  T.to(rest, { y: 0, duration: 0.3 }, 43.3);
  T.to(r, { opacity: 1, duration: 0.15 }, 43.45);
  cue("hide", 43.5);
  sayIn(b, 43.7, 0.04);
  const s = r.querySelector(".s"), left = { n: 10 };
  T.to(left, { n: 0, duration: 0.85, ease: "power1.in" }, 43.85);
  painters.push(() => (s.textContent = `${WORDS.terminal} · ${WORDS.left(Math.max(1, Math.ceil(left.n)))}`));
  for (let i = 0; i < 9; i++) cue("clock", 44 + 0.7 * Math.sqrt(i / 9), 0.6);
  T.to(r, { opacity: 0, filter: "blur(7px)", scaleX: 1.1, duration: 0.3, ease: "power1.in" }, 44.7);
  T.to(rest, { y: -38, duration: 0.4, ease: "power3.inOut" }, 44.85);
  cue("vanish", 44.7);
}

const eight = scene("orange");
{
  wipe(seven, eight, 45.25, { x: 300, y: 1500, r: -50 });
  loops(eight, "#fff", 0.1);
  const a = say(WORDS.newMac, 0, 96, 1920, eight.cam, LANG === "it" ? 96 : 116);
  a.style.textAlign = "center";
  sayIn(a, 45.95);
  // The old one and the new one. What the button of the settings does is under each.
  const [old, fresh] = [150, 1050].map((x, i) => {
    const m = px(el("mac", `<div class="screen"></div><div class="base"></div>`, eight.cam), { left: x, top: 290 });
    T.fromTo(m, { y: 900 }, { y: 0, duration: 0.8, ease: "expo.out" }, 45.9 + i * 0.1);
    m.panel = panel("dark", [[WORDS.pinned, ["team"]], [WORDS.today, ["ticket", "link", "color", "file"]]], [`↩ ${WORDS.copy}`, `↑↓ ${WORDS.choose}`], m.firstChild);
    gsap.set(m.panel, { x: 122, y: 26, scale: 1.13, transformOrigin: "0 0" });
    m.row = px(el("setting", `${WORDS.file}<span>${WORDS.export}</span><span>${WORDS.import}</span>`, m), {});
    return m;
  });
  const push = (b, t) => {
    T.to(b, { backgroundColor: "#16181d", color: "#fff", scale: 0.94, duration: 0.07 }, t - 0.05);
    T.to(b, { scale: 1, duration: 0.25, ease: "back.out(3)" }, t + 0.05);
    cue("key", t);
  };
  push(old.row.children[0], 46.75);
  push(fresh.row.children[1], 47.75);
  const file = el("doc", `<svg viewBox="0 0 150 190" width="150" height="190"><path d="M18 2H100L148 50V172A16 16 0 0 1 132 188H18A16 16 0 0 1 2 172V18A16 16 0 0 1 18 2Z" fill="#fff"/><path d="M100 2V38A12 12 0 0 0 112 50H148Z" fill="#dfe3ea"/></svg><div class="mark">${clipIcon(84)}</div><b>Copylatch History<br>2027-01-07.copylatch</b>`, eight.cam);
  T.fromTo(file, { x: 510, y: 480, scale: 0.2, opacity: 0 }, { x: 960, y: 430, scale: 1, opacity: 1, duration: 0.55, ease: "power3.out" }, 46.8);
  T.to(file, { x: 1410, y: 480, scale: 0.2, duration: 0.35, ease: "power3.in" }, 47.5);
  T.set(file, { opacity: 0 }, 47.85);
  cue("pop", 46.85);
  const q = fresh.panel, parts = [q.sects[WORDS.pinned], q.rows.team, q.sects[WORDS.today], ...["ticket", "link", "color", "file"].map(i => q.rows[i])];
  T.fromTo(parts, { opacity: 0, y: 24 }, { opacity: 1, y: 0, duration: 0.4, ease: "back.out(1.5)", stagger: 0.06 }, 47.85);
  for (let i = 0; i < 5; i++) cue("tag" + i, 47.9 + i * 0.09, 0.6);
  cue("latch", 47.85, 0.7);
  cue("done", 48.5);
  const note = px(el("small", WORDS.open, eight.cam), { position: "absolute", left: 0, top: "985px", width: "1920px", textAlign: "center", fontSize: "28px", opacity: 0 });
  T.to(note, { opacity: 1, duration: 0.4 }, 46.6);
  drift(eight, 46.5, 4.2);
}

// MARK: 8. What it weighs

const nine = scene("ink");
{
  wipe(eight, nine, 49.75, { x: 1500, y: 1500 });
  const c = document.createElement("canvas"), D = 2;
  px(c, { position: "absolute", left: 0, top: 0, width: "1920px", height: "1080px" });
  c.width = 1920 * D;
  c.height = 1080 * D;
  nine.cam.append(c);
  const g = c.getContext("2d"), W = 1920 / 37, H = 1080 / 27, v = { n: 0, dim: 0, in: 0 };
  // 37 by 27 is 999. Out of the middle, each a little later than the one before.
  const all = Array.from({ length: 999 }, (_, i) => {
    const x = (i % 37 + 0.5) * W, y = (Math.floor(i / 37) + 0.5) * H;
    return { x, y, far: Math.hypot(x - 960, (y - 540) * 1.3), tint: ["#fff", "#cfd5e0", "#ff8f42", "#aab3c4"][Math.floor(Math.abs(Math.sin(i * 12.9898) * 43758.5453) % 4)] };
  }).sort((a, b) => a.far - b.far);
  T.to(v, { n: 999, duration: 1.2, ease: "power1.inOut" }, 50.45);
  T.to(v, { dim: 1, duration: 0.5, ease: "none" }, 50.6);
  T.to(v, { in: 1, duration: 0.7, ease: "power3.in" }, 53.6);
  painters.push(now => {
    if (now < 49.5 || now > 54.7) return;
    g.setTransform(D, 0, 0, D, 0, 0);
    g.clearRect(0, 0, 1920, 1080);
    all.forEach((e, i) => {
      const age = Math.min(1, Math.max(0, (v.n - i) / 60));
      if (!age) return;
      const pull = Math.min(1, v.in * (1.35 - e.far / 3400)), k = (1 - (1 - age) ** 3) * (1 - pull * 0.75);
      const x = e.x + (960 - e.x) * pull, y = e.y + (540 - e.y) * pull;
      g.globalAlpha = age * (1 - v.dim * 0.8 * (1 - v.in));
      g.fillStyle = e.tint;
      g.beginPath();
      g.roundRect(x - 11 * k, y - 13 * k, 22 * k, 26 * k, 5 * k);
      g.moveTo(x + 2.8 * k, y - 7 * k);
      g.arc(x, y - 7 * k, 2.8 * k, 0, 7);
      g.fill("evenodd");
    });
  });
  const a = say(`999 ${WORDS.clips}`, 0, 250, 1920, nine.cam, 230), b = say(`28 MB`, 0, 480, 1920, nine.cam, 330), d = say(WORDS.memory, 0, 800, 1920, nine.cam, 110);
  for (const e of [a, b, d]) e.style.textAlign = "center";
  b.style.color = "#ff8f42";
  const num = a.words[0];
  num.style.fontVariantNumeric = "tabular-nums";
  T.to(a.words, { y: 0, duration: 0.5, ease: "expo.out", stagger: 0.05 }, 50.5);
  painters.push(() => (num.textContent = Math.round(v.n)));
  gsap.set(a, { y: 170 });
  T.to(a, { y: -90, scale: 0.5, transformOrigin: "960px 120px", duration: 0.5, ease: "power3.inOut" }, 51.8);
  T.to(b.words, { y: 0, duration: 0.6, ease: "expo.out", stagger: 0.06 }, 52);
  T.to(d.words, { y: 0, duration: 0.6, ease: "expo.out", stagger: 0.06 }, 52.2);
  b.style.top = "330px";
  d.style.top = "680px";
  const note = px(el("small", WORDS.measured, nine.cam), { position: "absolute", left: 0, top: "985px", width: "1920px", textAlign: "center", fontSize: "26px", color: "#c3c9d4", opacity: 0 });
  T.to(note, { opacity: 1, duration: 0.4 }, 52.3);
  cue("rain", 50.5);
  cue("boom", 52);
  sayOut(a, 53.5);
  sayOut(b, 53.5);
  sayOut(d, 53.5);
  T.to(note, { opacity: 0, duration: 0.2 }, 53.5);
}

// MARK: 9. The end

const ten = scene("paper");
{
  wipe(nine, ten, 53.95, { x: 960, y: 560, s: 0.05, r: 0 });
  const r = rig(ten.cam, 1100);
  Object.assign(r.v, { l: 1, r: 1, f: 1, gate: 1 });
  gsap.set(r, { transformOrigin: "550px 550px" });
  T.fromTo(r, { x: 410, y: -10, scale: 0.3 }, { x: 410, y: -10, scale: 0.92, duration: 0.7, ease: "back.out(1.3)" }, 54.5);
  T.to(r.v, { gate: 0, duration: 0.1, ease: "power2.in" }, 54.92);
  r.swing(54.6, 8);
  r.swing(55, -7);
  cue("latch", 55, 1.2);
  T.to(r.v, { tile: 1, duration: 0.4, ease: "power1.inOut" }, 55.35);
  T.to(r, { x: 455 - 550, scale: 0.47, y: 540 - 550, duration: 0.75, ease: "power4.inOut" }, 55.3);
  const name = say("Copylatch", 760, 300, 1200, ten.cam, 214), line = say(WORDS.free, 772, 535, 1100, ten.cam, 64);
  sayIn(name, 55.7);
  sayIn(line, 55.9, 0.04);
  const url = px(el("small", "copylatch.antoniocogo.com", ten.cam), { position: "absolute", left: "770px", top: "642px", padding: "18px 34px", borderRadius: "20px", background: "linear-gradient(#ff8f42,#ee5a14)", color: "#16181d", fontWeight: 700, fontSize: "42px" });
  T.fromTo(url, { opacity: 0, y: 40 }, { opacity: 1, y: 0, duration: 0.6, ease: "back.out(1.6)" }, 56.1);
  const more = px(el("small", `${WORDS.mac} · ${WORDS.local}`, ten.cam), { position: "absolute", left: "774px", top: "760px", fontSize: "32px", color: "#4d5462", opacity: 0 });
  T.to(more, { opacity: 1, duration: 0.6 }, 56.4);
  drift(ten, 56.1, 4);
  cue("chord", 56);
}

// MARK: Playing it

window.FILM = { length: 60, cues };
window.seek = t => {
  T.time(t, false);
  for (const p of painters) p(t);
};
await document.fonts.load("700 100px Archivo");
await Promise.all([...document.images].map(i => i.decode().catch(() => {})));
// The first time, in order: each move starts from where the one before it ended.
for (let t = 0; t < 60.5; t += 0.05) seek(t);
seek(0);
window.ready = true;

// In a browser it plays by itself: ?t=12 stops at a moment.
if (!window.RENDER) {
  const at = new URLSearchParams(location.search).get("t"), began = performance.now();
  if (at) seek(+at);
  else (function play() {
    seek(((performance.now() - began) / 1000) % FILM.length);
    requestAnimationFrame(play);
  })();
}
