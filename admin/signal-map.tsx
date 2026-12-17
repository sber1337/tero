import React, { useEffect, useRef } from "react";
import { feature } from "topojson-client";
import type { MultiPolygon, Topology } from "topojson-specification";
import earth from "world-atlas/land-110m.json";

type Point = { x: number; y: number };
type City = Point & { name: string };
type Flight = {
  from: City;
  to: City;
  start: number;
  duration: number;
  lift: number;
};

// Illustrative locations only. The sign-in screen never reads the server catalog.
const locations: [string, string, number, number][] = [
  ["Сан-Франциско", "San Francisco", -122.42, 37.77],
  ["Нью-Йорк", "New York", -74, 40.71],
  ["Мехико", "Mexico City", -99.13, 19.43],
  ["Сан-Паулу", "São Paulo", -46.63, -23.55],
  ["Лондон", "London", -0.13, 51.51],
  ["Франкфурт", "Frankfurt", 8.68, 50.11],
  ["Стокгольм", "Stockholm", 18.06, 59.33],
  ["Лагос", "Lagos", 3.38, 6.52],
  ["Йоханнесбург", "Johannesburg", 28.05, -26.2],
  ["Дубай", "Dubai", 55.27, 25.2],
  ["Мумбаи", "Mumbai", 72.88, 19.08],
  ["Сингапур", "Singapore", 103.82, 1.35],
  ["Гонконг", "Hong Kong", 114.17, 22.32],
  ["Токио", "Tokyo", 139.69, 35.68],
  ["Сидней", "Sydney", 151.21, -33.87],
  ["Окленд", "Auckland", 174.76, -36.85],
];

const miller = (lat: number) =>
  1.25 * Math.asinh(Math.tan((lat * Math.PI) / 225));
const north = miller(83);
const southernLimit = -57;
const aspect = (north - miller(southernLimit)) / (2 * Math.PI);
const project = (lon: number, lat: number, width: number) => ({
  x: (width * (lon + 180)) / 360,
  y: (width * (north - miller(lat))) / (2 * Math.PI),
});

// Rasterize Natural Earth once, then sample land at the centers of a staggered grid.
function landMask() {
  const mask = document.createElement("canvas");
  mask.width = 1440;
  mask.height = Math.ceil(mask.width * aspect);
  const ctx = mask.getContext("2d")!;
  const land = feature(
    earth as unknown as Topology,
    earth.objects.land.geometries[0] as MultiPolygon,
  );
  for (const polygon of land.geometry.coordinates) {
    ctx.beginPath();
    for (const boundary of polygon) {
      if (boundary.every(([, lat]) => lat < southernLimit)) continue;
      // Unwrap rings that cross the antimeridian before clipping at either edge.
      let prev = boundary[0][0];
      const points = boundary.map(([lon, lat]) => {
        lon += 360 * Math.round((prev - lon) / 360);
        prev = lon;
        return project(lon, lat, mask.width);
      });
      for (const offset of [-mask.width, 0, mask.width]) {
        if (
          !points.some(({ x }) => x + offset >= 0 && x + offset <= mask.width)
        )
          continue;
        points.forEach(({ x, y }, index) => {
          if (index) ctx.lineTo(x + offset, y);
          else ctx.moveTo(x + offset, y);
        });
        ctx.closePath();
      }
    }
    ctx.fill("evenodd");
  }
  const pixels = ctx.getImageData(0, 0, mask.width, mask.height).data;
  return (x: number, y: number, width: number) => {
    const scale = mask.width / width;
    const col = Math.floor(x * scale),
      row = Math.floor(y * scale);
    if (col < 0 || col >= mask.width || row < 0 || row >= mask.height)
      return false;
    return pixels[(row * mask.width + col) * 4 + 3] > 100;
  };
}

function dot(ctx: CanvasRenderingContext2D, p: Point, radius: number) {
  ctx.moveTo(p.x + radius, p.y);
  ctx.arc(p.x, p.y, radius, 0, Math.PI * 2);
}

function drawFlight(
  ctx: CanvasRenderingContext2D,
  f: Flight,
  progress: number,
) {
  const { from, to, lift } = f;
  const dx = to.x - from.x,
    dy = to.y - from.y;
  const at = (u: number) => ({
    x: from.x + dx * u,
    y: from.y + dy * u - 4 * lift * u * (1 - u),
  });
  // The tangent at the start of a sub-arc determines its quadratic control point.
  const stroke = (a: number, b: number) => {
    const p = at(a),
      q = at(b);
    ctx.beginPath();
    ctx.moveTo(p.x, p.y);
    ctx.quadraticCurveTo(
      p.x + (dx * (b - a)) / 2,
      p.y + ((dy - 4 * lift * (1 - 2 * a)) * (b - a)) / 2,
      q.x,
      q.y,
    );
    ctx.stroke();
  };
  const end = Math.min(1, progress),
    start = Math.max(0, progress - 0.31);
  ctx.lineWidth = 1;
  ctx.strokeStyle = `rgba(173,151,255,${0.19 * Math.min(1, (1.6 - progress) / 0.6)})`;
  stroke(0, end);
  if (start >= end) return;
  const p = at(start),
    q = at(end);
  const tail = ctx.createLinearGradient(p.x, p.y, q.x, q.y);
  tail.addColorStop(0, "#a58aff00");
  tail.addColorStop(0.7, "#b09aff");
  tail.addColorStop(1, "#f1edff");
  ctx.globalAlpha = Math.min(1, (1.31 - progress) / 0.31);
  ctx.lineWidth = 1.6;
  ctx.strokeStyle = tail;
  stroke(start, end);
  ctx.fillStyle = "#faf8ff";
  ctx.beginPath();
  dot(ctx, q, 2);
  ctx.fill();
  ctx.globalAlpha = 1;
}

function animateMap(
  base: HTMLCanvasElement,
  overlay: HTMLCanvasElement,
  label: HTMLSpanElement,
  ru: boolean,
) {
  const land = base.getContext("2d"),
    ctx = overlay.getContext("2d");
  if (!land || !ctx) return;
  const isLand = landMask();
  const reduce = matchMedia("(prefers-reduced-motion: reduce)");
  let w = 0,
    h = 0,
    spacing = 0,
    radius = 0;
  let cities: City[] = [],
    dots: Point[] = [],
    flights: Flight[] = [];
  let pulses: { point: Point; start: number }[] = [];
  let hover: City | undefined;
  let frame = 0,
    clock = 0,
    last = 0,
    next = 0,
    route = 0;
  const routes = [
    [0, 1],
    [13, 11],
    [3, 2],
    [9, 14],
    [1, 5],
    [12, 15],
    [2, 4],
    [11, 10],
    [14, 13],
    [1, 3],
    [8, 9],
    [3, 0],
    [6, 13],
    [15, 11],
  ];

  function send(from: City, to: City, start: number) {
    if (flights.length >= 12) return;
    const distance = Math.hypot(to.x - from.x, to.y - from.y);
    const lift = Math.min(distance * 0.17, Math.min(from.y, to.y) * 0.86);
    const duration = 1100 + (distance / w) * 1950;
    flights.push({ from, to, start, duration, lift });
    pulses.push({ point: from, start }, { point: to, start: start + duration });
  }

  function resize() {
    w = base.clientWidth;
    h = base.clientHeight;
    if (!w || !h) return;
    const dpr = Math.min(devicePixelRatio, 2, Math.sqrt(6000000 / (w * h)));
    for (const canvas of [base, overlay]) {
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
      canvas.getContext("2d")!.setTransform(dpr, 0, 0, dpr, 0, 0);
    }
    const portrait = h > w;
    const width = portrait
      ? w * 1.05
      : Math.min(Math.max(w * 0.985, h * 1.52), h / aspect);
    const left = (w - width) / 2,
      top = portrait
        ? Math.max(
            52,
            (h - Math.min(430, w * 0.14 + 300)) / 2 - width * aspect * 0.78,
          )
        : (h - width * aspect) / 2 +
          Math.min(h * 0.036, Math.max(0, (h - width * aspect) / 2));
    spacing = portrait
      ? Math.max(3, width / 148)
      : Math.min(10, Math.max(4.5, width / 200));
    radius = spacing * 0.235;
    dots = [];
    land!.fillStyle = "#37363c";
    land!.beginPath();
    for (let row = 0; row * spacing * 0.866 < width * aspect; row++) {
      const y = row * spacing * 0.866;
      for (let x = (row % 2) * spacing * 0.5; x < width; x += spacing) {
        if (!isLand(x, y, width)) continue;
        const p = { x: left + x, y: top + y };
        dots.push(p);
        dot(land!, p, radius);
      }
    }
    land!.fill();
    cities = locations.map(([local, en, lon, lat]) => {
      const p = project(lon, lat, width);
      return { x: left + p.x, y: top + p.y, name: ru ? local : en };
    });
    flights = [];
    pulses = [];
    next = clock + 480;
    if (!reduce.matches) {
      send(cities[0], cities[1], clock - 750);
      send(cities[13], cities[11], clock - 480);
      send(cities[3], cities[2], clock - 1280);
      route = 3;
    }
    clearHover();
    paint();
  }

  function paint() {
    if (!ctx || !cities.length) return;
    ctx.clearRect(0, 0, w, h);
    flights = flights.filter((f) => clock - f.start < f.duration * 1.6);
    for (const f of flights)
      if (clock >= f.start) drawFlight(ctx, f, (clock - f.start) / f.duration);
    pulses = pulses.filter((p) => clock - p.start < 900);
    for (const { point, start } of pulses) {
      const t = (clock - start) / 900;
      if (t < 0) continue;
      const wave = spacing * (1 + 9 * t);
      ctx.strokeStyle = `rgba(171,145,255,${0.6 * (1 - t) ** 2})`;
      ctx.beginPath();
      dot(ctx, point, 5 + 18 * t);
      ctx.stroke();
      ctx.fillStyle = "#b59cff";
      for (const p of dots) {
        const dx = p.x - point.x,
          dy = p.y - point.y;
        if (
          Math.abs(dx) > wave + spacing * 2 ||
          Math.abs(dy) > wave + spacing * 2
        )
          continue;
        const gain =
          (1 -
            Math.abs(Math.sqrt(dx * dx + dy * dy) - wave) / (spacing * 1.85)) *
          (1 - t);
        if (gain <= 0) continue;
        ctx.globalAlpha = gain;
        ctx.beginPath();
        dot(ctx, p, radius * (1 + 0.65 * gain));
        ctx.fill();
      }
      ctx.globalAlpha = 1;
    }
    for (const city of cities) {
      ctx.fillStyle = hover === city ? "white" : "#b9a2ff";
      ctx.beginPath();
      dot(ctx, city, hover === city ? 4.8 : Math.max(3, spacing * 0.4));
      ctx.fill();
    }
  }

  function tick(time: number) {
    if (cities.length && time - last >= 1000 / 40) {
      clock += Math.min(65, time - last);
      last = time;
      if (clock >= next) {
        const [a, b] = routes[route++ % routes.length];
        send(cities[a], cities[b], clock);
        next = clock + 690;
      }
      paint();
    }
    frame = requestAnimationFrame(tick);
  }
  function syncMotion() {
    cancelAnimationFrame(frame);
    if (reduce.matches) {
      flights = [];
      pulses = [];
      paint();
    } else if (!document.hidden) {
      last = performance.now();
      frame = requestAnimationFrame(tick);
    }
  }
  function hit(event: PointerEvent | MouseEvent) {
    return cities.find(
      (p) => Math.hypot(event.offsetX - p.x, event.offsetY - p.y) < 17,
    );
  }
  function clearHover() {
    hover = undefined;
    label.hidden = true;
    overlay.style.cursor = "";
    if (reduce.matches) paint();
  }
  function pointer(event: PointerEvent | MouseEvent) {
    const city = hit(event);
    if (city === hover) return;
    if (!city) return clearHover();
    hover = city;
    overlay.style.cursor = "pointer";
    label.textContent = city.name;
    label.hidden = false;
    const card = overlay
      .closest(".login")
      ?.querySelector("article")
      ?.getBoundingClientRect();
    const edge =
      card && city.x < card.left && city.y >= card.top && city.y <= card.bottom
        ? card.left
        : w;
    const left =
      city.x + label.offsetWidth + 20 > edge
        ? city.x - label.offsetWidth - 12
        : city.x + 12;
    label.style.left =
      Math.max(6, Math.min(w - label.offsetWidth - 6, left)) + "px";
    label.style.top = Math.max(20, Math.min(h - 20, city.y)) + "px";
    if (reduce.matches) paint();
  }
  function burst(event: MouseEvent) {
    pointer(event);
    if (!hover || reduce.matches) return;
    const origin = cities.indexOf(hover);
    for (const [i, offset] of [1, 3, 7].entries())
      send(hover, cities[(origin + offset) % cities.length], clock + i * 100);
  }
  const observer = new ResizeObserver(resize);
  observer.observe(base);
  overlay.addEventListener("pointermove", pointer);
  overlay.addEventListener("pointerleave", clearHover);
  overlay.addEventListener("click", burst);
  document.addEventListener("visibilitychange", syncMotion);
  reduce.addEventListener("change", syncMotion);
  syncMotion();
  return () => {
    cancelAnimationFrame(frame);
    observer.disconnect();
    overlay.removeEventListener("pointermove", pointer);
    overlay.removeEventListener("pointerleave", clearHover);
    overlay.removeEventListener("click", burst);
    document.removeEventListener("visibilitychange", syncMotion);
    reduce.removeEventListener("change", syncMotion);
  };
}

export function SignalMap({ ru }: { ru: boolean }) {
  const base = useRef<HTMLCanvasElement>(null),
    overlay = useRef<HTMLCanvasElement>(null),
    label = useRef<HTMLSpanElement>(null);
  useEffect(
    () => animateMap(base.current!, overlay.current!, label.current!, ru),
    [ru],
  );
  return (
    <div className="signal-map" aria-hidden="true">
      <canvas ref={base} />
      <canvas ref={overlay} />
      <span ref={label} hidden />
    </div>
  );
}
