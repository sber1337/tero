import React, { useState } from "react";
import { createRoot } from "react-dom/client";
import { Brand, Icon, Orbit, sections } from "./icons";
import providers from "../crates/tero-ai/providers.json";
import "./style.css";
import { Login, Secret } from "./login";
import { TelegramPanel } from "./telegram";
type Row = Record<string, any>;
function random() {
  return crypto.getRandomValues(new Uint8Array(32));
}
function b64(a: Uint8Array) {
  return btoa(String.fromCharCode(...a))
    .replaceAll("+", "-")
    .replaceAll("/", "_")
    .replaceAll("=", "");
}
function seed() {
  return Array.from(
    random(),
    (v) => "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567"[v % 32],
  ).join("");
}
const device =
  localStorage.teroDevice ?? (localStorage.teroDevice = crypto.randomUUID());
const defaults = `version: 1
servers:
  production-web:
    diagnostics: true
    auto_recovery: false
    services:
      nginx:
        allowed_actions: [restart]
    limits:
      max_attempts: 2
      cooldown_seconds: 300
    on_failure: telegram`;

function ModelFields({
  ai,
  t,
}: {
  ai?: Row;
  t: (ru: string, en: string) => string;
}) {
  const [provider, setProvider] = useState<string>(
    ai?.provider ?? providers[0].name,
  );
  const [url, setUrl] = useState<string>(ai?.url ?? providers[0].url);
  const [model, setModel] = useState<string>(
    ai?.model ?? providers[0].models[0],
  );
  const endpoint = url
    .trim()
    .replace(/\/+$/, "")
    .replace(/^https:\/\/api\.deepseek\.com\/v1$/, "https://api.deepseek.com");
  const choices = providers.find((p) => p.url === endpoint)?.models ?? [];
  const [manual, setManual] = useState(!choices.includes(model));
  const custom = manual || !choices.includes(model);
  return (
    <>
      <label>
        {t("Провайдер", "Provider")}
        <span className="control">
          <Icon name="ai" />
          <select
            name="provider"
            value={provider}
            onChange={(event) => {
              const next = providers.find(
                (p) => p.name === event.target.value,
              )!;
              setProvider(next.name);
              setUrl(next.url);
              setModel(next.models[0] ?? "");
              setManual(!next.models.length);
            }}
          >
            {!providers.some((p) => p.name === provider) && (
              <option>{provider}</option>
            )}
            {providers.map((p) => (
              <option key={p.name}>{p.name}</option>
            ))}
          </select>
        </span>
      </label>
      <label>
        API URL
        <span className="control">
          <Icon name="globe" />
          <input
            required
            type="url"
            name="url"
            value={url}
            onChange={(event) => setUrl(event.target.value)}
          />
        </span>
      </label>
      {choices.length > 0 && (
        <label>
          {t("Модель", "Model")}
          <span className="control">
            <Icon name="model" />
            <select
              name={custom ? undefined : "model"}
              value={custom ? "" : model}
              onChange={(event) => {
                setManual(!event.target.value);
                setModel(event.target.value);
              }}
            >
              {choices.map((id) => (
                <option key={id}>{id}</option>
              ))}
              <option value="">{t("Другая модель…", "Other model…")}</option>
            </select>
          </span>
        </label>
      )}
      {custom && (
        <label>
          {t("Название модели", "Model name")}
          <span className="control">
            <Icon name="model" />
            <input
              name="model"
              autoComplete="off"
              required
              value={model}
              onChange={(event) => setModel(event.target.value)}
            />
          </span>
        </label>
      )}
      <label>
        {t("Ключ API", "API key")}
        <span className="control">
          <Icon name="key" />
          <input key={url} name="key" type="password" autoComplete="off" />
        </span>
      </label>
    </>
  );
}

type Translate = (ru: string, en: string) => string;
function Backups({
  t,
  call,
  run,
  reload,
  busy,
}: {
  t: Translate;
  call: (op: string, value?: Row) => Promise<Row>;
  run: (task: () => Promise<void>) => Promise<void>;
  reload: () => Promise<void>;
  busy: boolean;
}) {
  const [preview, setPreview] = useState<Row | null>(null);
  const input = React.useRef<HTMLInputElement>(null);
  async function download() {
    const { file } = await call("backup");
    const link = document.createElement("a");
    link.href = URL.createObjectURL(
      new Blob([file], { type: "application/octet-stream" }),
    );
    link.download = "tero-" + new Date().toISOString().slice(0, 10) + ".vault";
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 1000);
  }
  async function read(file: File) {
    setPreview(null);
    if (file.size > 15 * 1024 * 1024) throw Error("Size");
    const body = await file.text();
    const meta = await call("preview", { file: body });
    setPreview({ ...meta, file: body });
  }
  async function restore() {
    if (
      !preview ||
      !window.confirm(
        t(
          "Восстановить каталог и завершить все общие сеансы?",
          "Restore the catalog and close all shared sessions?",
        ),
      )
    )
      return;
    await call("restore", { file: preview.file, confirm: preview.proof });
    setPreview(null);
    await reload();
  }
  return (
    <article>
      <h2>{t("Копия каталога", "Catalog backup")}</h2>
      <p>
        {t(
          "Серверы, общие команды и зашифрованные записи My Key. Для восстановления нужен тот же мастер-ключ. Для полной копии сохраните базы PostgreSQL и ClickHouse отдельно.",
          "Servers, shared commands and encrypted My Key records. Restore with the same master key. For a full backup, save PostgreSQL and ClickHouse separately.",
        )}
      </p>
      <div className="backup-actions">
        <button disabled={busy} onClick={() => run(download)}>
          {t("Скачать копию", "Download backup")}
        </button>
        <input
          ref={input}
          hidden
          type="file"
          accept=".vault"
          onChange={(e) => {
            const file = e.target.files?.[0];
            e.target.value = "";
            if (file) run(() => read(file));
          }}
        />
        <button disabled={busy} onClick={() => input.current?.click()}>
          {t("Открыть копию", "Open backup")}
        </button>
      </div>
      {preview && (
        <div>
          <h3>{new Date(preview.at * 1000).toLocaleString()}</h3>
          <p>
            {preview.hosts} · {t("Серверы", "Servers")} &nbsp; {preview.records}{" "}
            · My Key{" "}
            {preview.commands && " · " + t("Общие команды", "Shared commands")}
          </p>
          <p>
            {t(
              "Серверы с теми же ID и общие команды будут заменены. Проверьте права на папки. Общие сеансы завершатся, мониторинг восстановленных серверов отключится. My Key получит только недостающие записи. Ключи доступа не изменятся.",
              "Matching server IDs and saved commands will be replaced. Check folder permissions. Shared sessions will close and monitoring will be disabled for restored servers. Only missing My Key records will be added. Access keys stay unchanged.",
            )}
          </p>
          <div className="backup-actions">
            <button disabled={busy} onClick={() => setPreview(null)}>
              {t("Отмена", "Cancel")}
            </button>
            <button
              className="primary"
              disabled={busy}
              onClick={() => run(restore)}
            >
              {t("Восстановить", "Restore")}
            </button>
          </div>
        </div>
      )}
    </article>
  );
}
function Admin() {
  const [ru, lang] = useState(navigator.language.startsWith("ru")),
    t = (a: string, b: string) => (ru ? a : b);
  React.useEffect(() => {
    document.documentElement.lang = ru ? "ru" : "en";
  }, [ru]);
  const [token, login] = useState("");
  const [page, setPage] = useState(0),
    [enroll, setEnroll] = useState(""),
    [navOpen, setNavOpen] = useState(false),
    [busy, wait] = useState(false),
    [data, set] = useState<Row>({}),
    [result, display] = useState(""),
    [status, say] = useState(""),
    [logs, show] = useState<Row[]>([]);
  const [role, setRole] = useState("Viewer");
  const scoped = role !== "Personal" && role !== "Admin";
  const roleHelp: Record<string, string> = {
    Owner: t(
      "Управляет всем Vault. Только владелец может выдать ключ Admin.",
      "Manages the entire Vault. Only the owner can issue Admin keys.",
    ),
    Admin: t(
      "Управляет всеми серверами, участниками и настройками. Может входить в веб-панель.",
      "Manages all servers, members and settings. Can sign in to the web panel.",
    ),
    Viewer: t(
      "Видит метрики, журналы и общие сеансы по приглашению. Не может вводить команды.",
      "Can see metrics, logs and shared sessions by invitation. Cannot enter commands.",
    ),
    Operator: t(
      "Может подключаться по SSH, читать журналы и метрики, использовать общие команды и делиться сеансами. У ИИ нет доступа.",
      "Can use SSH, view logs and metrics, use shared commands and share sessions. No AI access.",
    ),
    Custom: t(
      "Выберите права вручную. Для работы ИИ отметьте «Доступ ИИ» и нужное право — SSH, журналы или мониторинг.",
      "Only the selected permissions apply. For AI, also grant SSH, logs or metrics for the actions it needs.",
    ),
    Personal: t(
      "Синхронизирует зашифрованный личный каталог между устройствами. Не даёт доступа к командным серверам.",
      "Syncs an encrypted personal catalog across devices. Does not grant access to team servers.",
    ),
  };
  const permissions: Record<string, string> = {
    ssh: "SSH",
    view: t("Просмотр сеансов", "View sessions"),
    share: t("Приглашение в сеанс", "Share sessions"),
    control: t("Управление сеансом", "Control sessions"),
    logs: t("Журналы", "Logs"),
    ai: t("Доступ ИИ", "AI access"),
    run: t("Общие команды", "Shared commands"),
    monitor: t("Мониторинг", "Monitoring"),
  };
  function go(next: number) {
    if (next !== page) setRole("Viewer");
    setPage(next);
    setEnroll("");
    setNavOpen(false);
    display("");
    say("");
    window.scrollTo(0, 0);
  }
  const pages = [
    t("Обзор", "Overview"),
    t("Серверы", "Servers"),
    t("Участники и ключи", "Members and keys"),
    t("Устройства", "Devices"),
    t("Команды", "Commands"),
    t("Сеансы", "Sessions"),
    t("Журналы", "Logs"),
    "AI",
    t("Восстановление", "Recovery"),
    t("Инциденты", "Incidents"),
    "Telegram",
    t("Аудит", "Audit"),
    t("Настройки", "Settings"),
  ];
  const save = t("Сохранить", "Save"),
    name = t("Название", "Name"),
    block = t("Отозвать", "Revoke"),
    refresh = t("Обновить", "Refresh");
  const call = React.useCallback(
    async (op: string, value: Row = {}, key = token, signal?: AbortSignal) => {
      const res = await fetch("/api/v1/" + op, {
        signal,
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          Authorization: "Bearer " + key,
          "X-Tero-Device": device,
        },
        body: JSON.stringify(value),
      });
      if (res.status === 401) {
        login("");
        setEnroll("");
        set({});
        display("");
        show([]);
      }
      if (!res.ok) throw Error(String(res.status));
      return await res.json();
    },
    [token],
  );
  const readTelegram = React.useCallback(
    async (signal: AbortSignal) =>
      (await call("overview", {}, token, signal)).telegram,
    [call, token],
  );
  const updateTelegram = React.useCallback(
    (id: number | null) =>
      set((prev) => (prev.telegram === id ? prev : { ...prev, telegram: id })),
    [],
  );
  async function load(key = token) {
    const [catalog, stats] = await Promise.all([
      call("catalog", {}, key),
      call("overview", {}, key),
    ]);
    set({ ...catalog, ...stats });
  }
  async function run(fn: () => Promise<void>) {
    wait(true);
    say("");
    try {
      await fn();
      say("OK");
    } catch {
      say(
        t(
          "Проверьте доступ, данные формы и подключение.",
          "Check access, form values and connection.",
        ),
      );
    } finally {
      wait(false);
    }
  }
  function form(
    title: string,
    children: React.ReactNode,
    fn: (v: Row) => Promise<void>,
    button = save,
  ) {
    return (
      <article>
        <h2>
          <Icon name={sections[page]} />
          {title}
        </h2>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            const node = e.currentTarget;
            const v = Object.fromEntries(new FormData(node));
            run(async () => {
              await fn(v);
              await load();
              node.reset();
              if (page === 2) setRole("Viewer");
            });
          }}
        >
          {children}
          <button disabled={busy} className="primary">
            {button}
          </button>
        </form>
      </article>
    );
  }
  const field = (
    id: string,
    label: string,
    value = "",
    type = "text",
    required = true,
  ) => (
    <label className="field">
      {label}
      <span className="control">
        <Icon
          name={
            (
              {
                key: "key",
                password: "key",
                code: "lock",
                group: "folder",
                addr: "server",
                user: "members",
                url: "globe",
                model: "model",
                port: "network",
                fingerprint: "lock",
              } as Record<string, string>
            )[id] ?? (type === "password" ? "key" : sections[page])
          }
        />
        <input
          required={required}
          autoComplete="off"
          name={id}
          type={type}
          defaultValue={value}
        />
      </span>
    </label>
  );
  const area = (id: string, label: string, val: string) => (
    <label>
      {label}
      <textarea
        rows={Math.min(16, val.split("\n").length + 2)}
        name={id}
        defaultValue={val}
      />
    </label>
  );
  const columns: Record<string, string> = {
    host: t("Сервер", "Server"),
    group: t("Папка", "Folder"),
    name,
    rights: t("Права", "Permissions"),
    action: t("Действие", "Action"),
    at: t("Время", "Time"),
    seen: t("Последний вход", "Last seen"),
    id: "ID",
    device: t("Устройство", "Device"),
    member: t("Участник", "Member"),
    actor: t("Инициатор", "Actor"),
    resource: t("Ресурс", "Resource"),
    kind: t("Событие", "Event"),
    service: t("Служба", "Service"),
    state: t("Статус", "Status"),
    revoked: t("Отозван", "Revoked"),
    online: t("В сети", "Online"),
    blocked: t("Заблокирован", "Blocked"),
    owner: t("Владелец", "Owner"),
    control: t("Управление", "Control"),
    body: t("Сообщение", "Message"),
    source: t("Источник", "Source"),
    expires: t("Действует до", "Expires"),
    report: t("Отчёт", "Report"),
    revision: t("Версия", "Revision"),
    approver: t("Решение", "Approver"),
    monitor: t("Мониторинг", "Monitoring"),
    cpu: "CPU",
    ram: "RAM",
    disk: t("Диск", "Disk"),
    uptime: t("Время работы", "Uptime"),
    alarms: t("Проблемы", "Alerts"),
  };
  function memberGrant(grant: Row) {
    const limited = ["Viewer", "Operator", "Custom"].includes(grant.role);
    return (
      <details className="member-grant">
        <summary>{grant.role === "Personal" ? "My Key" : grant.role}</summary>
        <p>{roleHelp[grant.role]}</p>
        {limited && (
          <>
            <div>
              {pages[1]} ·{" "}
              {grant.hosts?.includes("*")
                ? t("Все", "All")
                : grant.hosts?.join(", ") || "—"}
            </div>
            <div>
              {t("Папки", "Folders")} · {grant.groups?.join(", ") || "—"}
            </div>
          </>
        )}
        {grant.role === "Custom" && (
          <div>
            {columns.rights} ·{" "}
            {grant.rights
              ?.map((id: string) => permissions[id] ?? id)
              .join(", ") || "—"}
          </div>
        )}
        <div>
          {t("Лимит устройств", "Device limit")} · {grant.devices || "—"}
        </div>
        <div>
          {columns.expires} ·{" "}
          {grant.expires
            ? new Date(grant.expires * 1000).toLocaleString(
                ru ? "ru-RU" : "en-GB",
              )
            : "—"}
        </div>
      </details>
    );
  }
  const table = (rows: Row[] = [], action?: (r: Row) => React.ReactNode) => (
    <article className="records">
      {rows.length ? (
        <table>
          <thead>
            <tr>
              {Object.keys(rows[0]).map((k) => (
                <th scope="col" key={k}>
                  {columns[k] ?? k}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map((r, i) => (
              <tr key={i}>
                {Object.entries(r).map(([k, v]) => (
                  <td key={k} data-label={columns[k] ?? k}>
                    {k === "rights" && v?.role
                      ? memberGrant(v)
                      : v == null || v === "" || (k === "expires" && v === 0)
                        ? "—"
                        : typeof v === "boolean"
                          ? v
                            ? t("Да", "Yes")
                            : t("Нет", "No")
                          : k === "at" || k === "seen" || k === "expires"
                            ? new Date(Number(v) * 1000).toLocaleString(
                                ru ? "ru-RU" : "en-GB",
                              )
                            : Array.isArray(v)
                              ? v.join(", ") || "—"
                              : typeof v === "object"
                                ? JSON.stringify(v)
                                : String(v)}
                  </td>
                ))}
                {action && <td>{action(r)}</td>}
              </tr>
            ))}
          </tbody>
        </table>
      ) : (
        <div className="empty">
          <Icon name={sections[page]} />
          {t("Записей пока нет", "No entries yet")}
        </div>
      )}
    </article>
  );
  const setting = (name: string, value: unknown) =>
    call("settings", { name, value });
  const toggle = (
    <button onClick={() => lang(!ru)}>
      <Icon name="globe" />
      {ru ? "EN" : "RU"}
    </button>
  );
  const info = (
    <span className={status === "OK" ? "ok" : "error"}>
      {busy
        ? t("Загрузка…", "Loading…")
        : status === "OK"
          ? page === 0 || page === 10
            ? ""
            : t("Готово", "Done")
          : status}
    </span>
  );
  if (!token)
    return (
      <Login
        ru={ru}
        toggle={toggle}
        authenticate={async (values) => {
          const session = await call("login", values);
          await load(session.token);
          say("");
          login(session.token);
        }}
      />
    );
  const hosts = data.hosts ?? [],
    monitored = hosts.filter((h: Row) => h.monitor?.enabled),
    members = data.members ?? [];
  return (
    <main>
      <nav
        onKeyDown={(e) => {
          if (navOpen && e.key === "Escape") {
            setNavOpen(false);
            e.currentTarget
              .querySelector<HTMLButtonElement>(".nav-toggle")
              ?.focus();
          }
        }}
      >
        <h2>
          <Brand />
        </h2>
        <button
          className="nav-toggle"
          aria-expanded={navOpen}
          aria-controls="sections"
          onClick={() => setNavOpen(!navOpen)}
        >
          {t("Разделы", "Sections")}
          <Icon name="down" />
        </button>
        <div id="sections" className="links">
          {pages.map((p, i) => (
            <button
              key={i}
              className={page === i ? "active" : ""}
              aria-current={page === i ? "page" : undefined}
              onClick={() => go(i)}
            >
              <Icon name={sections[i]} />
              {p}
            </button>
          ))}
        </div>
      </nav>
      <section key={page}>
        <div className="line top">
          <h1 className="space">{pages[page]}</h1>
          {toggle}
          <button
            title={refresh}
            aria-label={refresh}
            onClick={() => run(() => load())}
          >
            <Icon name="reload" />
          </button>
          <button
            onClick={() =>
              run(async () => {
                try {
                  await call("logout");
                } finally {
                  location.reload();
                }
              })
            }
          >
            <Icon name="logout" />
            {t("Выйти", "Sign out")}
          </button>
        </div>
        <div role="status">{info}</div>
        {result && (
          <article className="result">
            <p>
              {t(
                "Скопируйте сейчас. После закрытия значение будет скрыто.",
                "Copy now. This value will be hidden after closing.",
              )}
            </p>
            <pre>{result}</pre>
            <button onClick={() => display("")}>{t("Закрыть", "Close")}</button>
          </article>
        )}
        {page === 0 && (
          <>
            <div className="stats">
              {[
                [1, hosts.length],
                [2, members.filter((m: Row) => !m.revoked).length],
                [5, data.rooms?.length],
                [9, data.incidents?.length],
              ].map(([i, n]) => (
                <button key={i} onClick={() => go(i)}>
                  <Icon name={sections[i]} />
                  <span>{pages[i]}</span>
                  <strong>{n ?? 0}</strong>
                </button>
              ))}
            </div>
            <h2>
              <Icon name="pulse" />
              {columns.monitor}
            </h2>
            {hosts.length === 0 ? (
              <article className="welcome">
                <Orbit name="server" />
                <h2>{t("В Vault нет серверов", "No servers in this Vault")}</h2>
                <p className="catalog-note">
                  {t(
                    "Здесь видны только серверы, добавленные в этот Vault. Локальный каталог и записи My Key остаются в клиенте.",
                    "Only servers added to this Vault appear here. Your local catalog and My Key entries stay in the desktop app.",
                  )}
                </p>
                <button className="primary" onClick={() => go(1)}>
                  <Icon name="plus" />
                  {t("Добавить сервер", "Add server")}
                </button>
              </article>
            ) : monitored.length === 0 ? (
              <article className="welcome monitoring-off">
                <h2>{t("Мониторинг выключен", "Monitoring is off")}</h2>
                <p className="catalog-note">
                  {t(
                    "Серверы сохранены в Vault. Чтобы видеть метрики, включите мониторинг в настройках сервера.",
                    "Your servers are saved in Vault. Enable monitoring in the server settings to see metrics.",
                  )}
                </p>
                <button onClick={() => go(1)}>
                  <Icon name="server" />
                  {pages[1]}
                </button>
              </article>
            ) : (
              table(
                monitored.map((h: Row) => ({
                  host: h.name,
                  at: h.health?.at,
                  cpu: h.health?.cpu == null ? null : h.health.cpu + "%",
                  ram: h.health?.ram == null ? null : h.health.ram + "%",
                  disk: h.health?.disk,
                  uptime: h.health?.uptime,
                  alarms: h.health?.alarms,
                })),
              )
            )}
            <h2>
              <Icon name="state-error" />
              {pages[9]}
            </h2>
            {table(data.incidents?.slice(0, 8))}
          </>
        )}
        {page === 1 && (
          <>
            {table(
              hosts.map((h: Row) => ({
                id: h.id,
                name: h.name,
                group: h.group,
                monitor: h.monitor,
              })),
            )}
            {form(
              t("Подключить сервер", "Connect server"),
              <>
                <p className="catalog-note">
                  {t(
                    "Vault подключается по SSH от имени указанного пользователя. Сверьте отпечаток ключа сервера с администратором. После сохранения назначьте участникам доступ по ID или папке.",
                    "Vault connects over SSH as the specified user. Verify the host key fingerprint with the administrator. After saving, grant members access by server ID or folder.",
                  )}
                </p>
                <div className="grid">
                  {field("id", "ID")}
                  {field("name", name)}
                  {field("group", t("Папка", "Folder"), "", "text", false)}
                  {field("addr", t("Адрес", "Address"))}
                  {field("port", t("Порт", "Port"), "22", "number")}
                  {field("user", t("Пользователь SSH", "SSH user"))}
                </div>
                {field(
                  "fingerprint",
                  t("Проверенный отпечаток SSH", "Verified SSH fingerprint"),
                  "SHA256:",
                )}
                {field(
                  "password",
                  t("Пароль или фраза ключа", "Password or key passphrase"),
                  "",
                  "password",
                  false,
                )}
                {area(
                  "private_key",
                  t("Закрытый ключ SSH", "SSH private key"),
                  "",
                )}
                {area(
                  "monitor",
                  t("Мониторинг и архив", "Monitoring and archive"),
                  JSON.stringify(
                    {
                      enabled: false,
                      threshold: 90,
                      services: [],
                      containers: [],
                      logs: [],
                      pattern: "",
                      http: "",
                    },
                    null,
                    2,
                  ),
                )}
              </>,
              async (v) => {
                if (
                  hosts.some((h: Row) => h.id === v.id) &&
                  !confirm(
                    t(
                      "Заменить настройки сервера?",
                      "Replace server settings?",
                    ),
                  )
                )
                  return;
                const { addr, port, user, password, private_key, fingerprint } =
                  v;
                await call("host", {
                  id: v.id,
                  name: v.name,
                  group: v.group,
                  monitor: JSON.parse(v.monitor),
                  ssh: {
                    addr,
                    port: +port,
                    user,
                    password,
                    private_key,
                    fingerprint,
                  },
                });
              },
            )}
          </>
        )}
        {page === 2 && (
          <>
            {table(
              members,
              (r) =>
                r.id !== "owner" &&
                !r.revoked && (
                  <button
                    onClick={() =>
                      confirm(block + " · " + r.name + "?") &&
                      run(async () => {
                        await call("revoke", { id: r.id });
                        await load();
                      })
                    }
                  >
                    {block}
                  </button>
                ),
            )}
            {form(
              t("Новый ключ", "New key"),
              <>
                <div className="grid">
                  {field("name", name)}
                  <label>
                    {t("Роль", "Role")}
                    <select
                      name="role"
                      value={role}
                      aria-describedby="role-help"
                      onChange={(e) => setRole(e.target.value)}
                    >
                      {["Viewer", "Operator", "Custom", "Personal", "Admin"]
                        .filter((x) => x !== "Admin" || data.role === "Owner")
                        .map((x) => (
                          <option key={x} value={x}>
                            {x === "Personal" ? "My Key" : x}
                          </option>
                        ))}
                    </select>
                  </label>
                </div>
                <div className="role-help">
                  <p id="role-help" aria-live="polite">
                    {roleHelp[role]}
                  </p>
                  <details>
                    <summary>{t("Сравнить роли", "Compare roles")}</summary>
                    <dl>
                      {Object.entries(roleHelp).map(([id, description]) => (
                        <div key={id}>
                          <dt>{id === "Personal" ? "My Key" : id}</dt>
                          <dd>{description}</dd>
                        </div>
                      ))}
                    </dl>
                  </details>
                </div>
                {scoped && (
                  <p className="scope-note">
                    {t(
                      "Укажите ID сервера или папку. Без них серверы не появятся в клиенте. Знак * в поле ID откроет доступ ко всем серверам.",
                      "Enter a server ID or folder. Without either, the client lists no servers. Use * in the ID field for access to all servers.",
                    )}
                  </p>
                )}
                <div className="grid">
                  {scoped && (
                    <>
                      {field(
                        "hosts",
                        t(
                          "ID серверов через запятую",
                          "Server IDs, comma separated",
                        ),
                        "",
                        "text",
                        false,
                      )}
                      {field(
                        "groups",
                        t("Папки через запятую", "Folders, comma separated"),
                        "",
                        "text",
                        false,
                      )}
                    </>
                  )}
                  {field(
                    "devices",
                    t("Лимит устройств", "Device limit"),
                    "2",
                    "number",
                  )}
                  {field(
                    "expires",
                    t("Действует до", "Expires"),
                    "",
                    "datetime-local",
                    false,
                  )}
                </div>
                {role === "Custom" && (
                  <div className="grant-options">
                    {Object.entries(permissions).map(([id, label]) => (
                      <label key={id}>
                        <input type="checkbox" name={id} />
                        {label}
                      </label>
                    ))}
                  </div>
                )}
              </>,
              async (v) => {
                const list = (s: string) =>
                  s
                    .split(",")
                    .map((x) => x.trim())
                    .filter(Boolean);
                const recovery = b64(random()),
                  key = b64(
                    new Uint8Array(
                      await crypto.subtle.digest(
                        "SHA-256",
                        new TextEncoder().encode("my/" + recovery),
                      ),
                    ),
                  ),
                  auth = b64(
                    new Uint8Array(
                      await crypto.subtle.digest(
                        "SHA-256",
                        new TextEncoder().encode("auth/" + key),
                      ),
                    ),
                  );
                const r = await call("key", {
                  name: v.name,
                  auth,
                  key_only: v.role === "Admin",
                  grant: {
                    role: v.role,
                    hosts: list(v.hosts ?? ""),
                    groups: list(v.groups ?? ""),
                    rights: Object.keys(permissions).filter(
                      (k) => v[k] === "on",
                    ),
                    devices: +v.devices,
                    expires: v.expires
                      ? Math.floor(Date.parse(v.expires) / 1000)
                      : 0,
                  },
                });
                display(
                  v.role === "Personal"
                    ? "my." +
                        key +
                        "\n\n" +
                        t(
                          "Сохраните резервный ключ отдельно.",
                          "Keep the recovery key separate.",
                        ) +
                        "\nrecovery." +
                        recovery
                    : r.key + (r.secret ? "\nTOTP · " + r.secret : ""),
                );
              },
              t("Создать", "Create"),
            )}
          </>
        )}
        {page === 3 &&
          table(
            data.devices,
            (r) =>
              !r.blocked && (
                <button
                  onClick={() =>
                    confirm(block + "?") &&
                    run(async () => {
                      await call("block", { id: r.member, device: r.device });
                      await load();
                    })
                  }
                >
                  {block}
                </button>
              ),
          )}
        {page === 4 &&
          form(
            pages[4],
            area("body", "JSON", JSON.stringify(data.commands ?? {}, null, 2)),
            (v) => setting("commands", JSON.parse(v.body)),
          )}
        {page === 5 && table(data.rooms)}
        {page === 6 && (
          <>
            {form(
              pages[6],
              <>
                {field(
                  "hosts",
                  t("Серверы", "Servers"),
                  hosts.map((h: Row) => h.id).join(","),
                )}
                {field("query", t("Поиск", "Search"), "", "text", false)}
                <div className="grid">
                  {field("start", t("С", "From"), "", "datetime-local", false)}
                  {field("end", t("До", "Until"), "", "datetime-local", false)}
                </div>
                <label>
                  <input type="checkbox" name="regex" />
                  {t("Регулярное выражение", "Regular expression")}
                </label>
              </>,
              async (v) =>
                show(
                  await call("logs", {
                    hosts: v.hosts
                      .split(",")
                      .map((s: string) => s.trim())
                      .filter(Boolean),
                    since: v.start ? Date.parse(v.start) / 1000 : 0,
                    until: v.end ? Date.parse(v.end) / 1000 : undefined,
                    regex: !!v.regex,
                    query: v.query,
                  }),
                ),
              t("Найти", "Search"),
            )}
            {table(logs)}
          </>
        )}
        {page === 7 &&
          form(
            t("Модель для диагностики", "Diagnostic model"),
            <ModelFields ai={data.ai} t={t} />,
            (v) => setting("ai", v),
          )}
        {page === 8 &&
          form(
            "permissions.yaml",
            <>
              <input
                aria-label={t("Импорт правил", "Import rules")}
                type="file"
                accept=".yaml,.yml"
                onChange={async (e) => {
                  const file = e.target.files?.[0],
                    editor = e.target.form?.querySelector("textarea");
                  if (!file || !editor) return;
                  if (file.size > 262144) {
                    say(t("Файл больше 256 КиБ", "File exceeds 256 KiB"));
                    return;
                  }
                  editor.value = await file.text();
                }}
              />
              {data.policy && (
                <a
                  download="permissions.yaml"
                  href={
                    "data:text/yaml;charset=utf-8," +
                    encodeURIComponent(data.policy)
                  }
                >
                  {t("Скачать сохранённые правила", "Download saved rules")}
                </a>
              )}
              {area(
                "policy",
                t("Правила доступа", "Access rules"),
                data.policy ?? defaults,
              )}
            </>,
            (v) => setting("policy", v.policy),
          )}
        {page === 9 && table(data.incidents)}
        {page === 10 && (
          <TelegramPanel
            ru={ru}
            user={data.telegram}
            busy={busy}
            save={(token) => setting("telegram", { token })}
            read={readTelegram}
            update={updateTelegram}
          />
        )}
        {page === 11 && table(data.audit)}
        {page === 12 && (
          <>
            {data.key_only &&
              (enroll ? (
                form(
                  t("Двухфакторная защита", "Two-factor authentication"),
                  <>
                    <Secret
                      ru={ru}
                      value={enroll}
                      label={t("Секрет TOTP", "TOTP secret")}
                      hint={t(
                        "Добавьте секрет в приложение для одноразовых кодов. Другие сеансы веб-панели завершатся.",
                        "Add this secret to your authenticator app. Other web sessions will end.",
                      )}
                    />
                    {field(
                      "key",
                      t("Ключ доступа", "Access key"),
                      "",
                      "password",
                    )}
                    {field("code", t("Код из приложения", "App code"))}
                    <button type="button" onClick={() => setEnroll("")}>
                      {t("Отменить", "Cancel")}
                    </button>
                  </>,
                  async (v) => {
                    await call("enable-totp", {
                      secret: enroll,
                      key: v.key.trim(),
                      code: v.code.replace(/\s/g, ""),
                    });
                    setEnroll("");
                  },
                  t("Включить", "Enable"),
                )
              ) : (
                <article>
                  <h2>{t("Вход по ключу", "Key sign-in")}</h2>
                  <button onClick={() => setEnroll(seed())}>
                    {t("Добавить второй фактор", "Add a second factor")}
                  </button>
                </article>
              ))}
            {form(
              "Webhook",
              <>
                <code>{location.origin}/api/v1/hook</code>
                {field("key", t("Ключ подписи", "Signing key"), "", "password")}
              </>,
              (v) => setting("webhook", v.key),
            )}
            {data.role === "Owner" && (
              <Backups t={t} call={call} run={run} reload={load} busy={busy} />
            )}
          </>
        )}
      </section>
    </main>
  );
}
createRoot(document.getElementById("root")!).render(<Admin />);
