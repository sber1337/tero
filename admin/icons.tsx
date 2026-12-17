/// <reference types="vite/client" />
import React from "react";
import logo from "../assets/icons/tero.svg?no-inline";
import rings from "../assets/illustrations/rings.svg?no-inline";

const assets = import.meta.glob<string>(
  "../assets/icons/{grid,server,members,display,command,terminal,logs,ai,pulse,state-error,paperplane,clock,settings,globe,reload,logout,key,lock,vault,arrow,plus,folder,network,state-ok,model,download,down,eye,copy,back}.svg",
  { query: "?url&no-inline", import: "default", eager: true },
);
export const sections = [
  "grid",
  "server",
  "members",
  "display",
  "command",
  "terminal",
  "logs",
  "ai",
  "pulse",
  "state-error",
  "paperplane",
  "clock",
  "settings",
];
const colors: Record<string, string> = {
  vault: "var(--sand)",
  key: "var(--sand)",
  folder: "var(--sand)",
  command: "var(--sand)",
  logs: "var(--blue)",
  server: "var(--blue)",
  paperplane: "var(--blue)",
  "state-ok": "#63d69a",
  display: "var(--blue)",
  members: "var(--teal)",
  pulse: "var(--teal)",
  ai: "var(--iris)",
  model: "var(--iris)",
  network: "var(--teal)",
};

export function Icon({ name }: { name: string }) {
  const url = assets["../assets/icons/" + name + ".svg"];
  return (
    <span
      aria-hidden="true"
      className="glyph"
      style={{ maskImage: "url(" + url + ")", color: colors[name] }}
    />
  );
}
export function Brand() {
  return (
    <span className="brand">
      <img width="31" height="31" src={logo} alt="" />
      Tero <span>Vault</span>
    </span>
  );
}
export function Orbit({ name }: { name: string }) {
  return (
    <span
      aria-hidden="true"
      className="orbit"
      style={{ backgroundImage: "url(" + rings + ")" }}
    >
      <Icon name={name} />
    </span>
  );
}
