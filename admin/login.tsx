import React, { useEffect, useState } from "react";
import { Brand, Icon } from "./icons";
import { SignalMap } from "./signal-map";
import "./login.css";

type Entry = "checking" | "unavailable" | "login" | "bootstrap";
type Props = {
  ru: boolean;
  toggle: React.ReactNode;
  authenticate: (args: { key: string; code?: string }) => Promise<void>;
};

async function needsSetup(signal: AbortSignal) {
  const res = await fetch("/api/v1/setup", { cache: "no-store", signal });
  // Servers predating the setup status route still accept normal sign-ins.
  if (res.status === 405 || res.status === 404) return "legacy";
  if (!res.ok) throw Error(String(res.status));
  const { required } = await res.json();
  if (typeof required !== "boolean") throw Error("Invalid setup status");
  return required;
}

function Reveal({
  visible,
  change,
  ru,
  label,
}: {
  visible: boolean;
  change: () => void;
  ru: boolean;
  label: string;
}) {
  const action = visible ? (ru ? "Скрыть" : "Hide") : ru ? "Показать" : "Show";
  return (
    <button
      type="button"
      className="reveal"
      aria-label={action + " " + label.toLowerCase()}
      title={action}
      aria-pressed={visible}
      onClick={change}
    >
      <Icon name="eye" />
    </button>
  );
}

export function Secret({
  ru,
  value,
  label,
  hint,
}: {
  ru: boolean;
  value: string;
  label: string;
  hint: string;
}) {
  const [visible, show] = useState(false);
  const [copied, mark] = useState(false);
  const [copyError, setCopyError] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => mark(false), 1800);
    return () => clearTimeout(timer);
  }, [copied]);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(value);
      setCopyError(false);
      mark(true);
    } catch {
      setCopyError(true);
    }
  };
  return (
    <div className="secret">
      <strong>{label}</strong>
      <p>{hint}</p>
      <div className="secret-value">
        <code>{visible ? value : "••••••••••••••••"}</code>
        <Reveal
          visible={visible}
          change={() => show(!visible)}
          label={label}
          ru={ru}
        />
        <button
          type="button"
          onClick={copy}
          aria-label={(ru ? "Скопировать " : "Copy ") + label.toLowerCase()}
          title={ru ? "Скопировать" : "Copy"}
        >
          <Icon name={copied ? "state-ok" : "copy"} />
        </button>
      </div>
      {copyError && (
        <p role="alert" className="copy-error">
          {ru
            ? "Не удалось скопировать. Откройте значение и скопируйте вручную."
            : "Couldn't copy. Reveal the value and copy it manually."}
        </p>
      )}
    </div>
  );
}

export function Login({ ru, toggle, authenticate }: Props) {
  const t = (a: string, b: string) => (ru ? a : b);
  const [entry, setEntry] = useState<Entry>("checking");
  const [challenge, setChallenge] = useState(false);
  const [legacy, setLegacy] = useState(false);
  const [key, setKey] = useState("");
  const [visible, show] = useState(false);
  const [busy, wait] = useState(false);
  const [error, setError] = useState<"auth" | "network" | null>(null);
  const keyLabel = t("Ключ владельца или администратора", "Owner or admin key");
  const personal = /^(?:my|recovery)\./i.test(key.trim());
  useEffect(() => {
    if (busy || entry === "login" || entry === "unavailable") return;
    let pending: AbortController | undefined;
    const check = async () => {
      if (pending) return;
      const request = new AbortController();
      pending = request;
      const timer = setTimeout(() => request.abort(), 10000);
      try {
        const required = await needsSetup(request.signal);
        if (!pending) return;
        if (required === true) {
          setEntry("bootstrap");
        } else {
          setLegacy(required === "legacy");
          setChallenge(required === "legacy");
          setEntry("login");
        }
      } catch {
        if (pending && entry === "checking") setEntry("unavailable");
      } finally {
        clearTimeout(timer);
        pending = undefined;
      }
    };
    if (entry === "checking") void check();
    window.addEventListener("focus", check);
    return () => {
      window.removeEventListener("focus", check);
      pending?.abort();
      pending = undefined;
    };
  }, [entry, busy]);

  async function submit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (busy || entry !== "login") return;
    show(false);
    // Personal and recovery keys must never be submitted to the login API.
    if (personal || !key.trim()) return;
    const form = event.currentTarget;
    const input = form.querySelector<HTMLInputElement>("input[name=code]");
    wait(true);
    setError(null);
    try {
      await authenticate({
        key: key.trim(),
        code: input?.value.replace(/\s/g, ""),
      });
    } catch (e) {
      if (e instanceof Error && e.message === "428") {
        setChallenge(true);
      } else {
        setError(
          e instanceof Error && e.message === "401" ? "auth" : "network",
        );
        input?.select();
      }
    } finally {
      wait(false);
    }
  }

  return (
    <div className="login">
      <SignalMap ru={ru} />
      <header className="line">
        <h1>
          <Brand />
        </h1>
        {toggle}
      </header>
      <article aria-busy={busy}>
        {entry === "checking" ? (
          <p role="status">{t("Проверяем хранилище…", "Checking vault…")}</p>
        ) : entry === "unavailable" ? (
          <>
            <h2>{t("Хранилище недоступно", "Vault unavailable")}</h2>
            <p role="alert">
              {t(
                "Не удалось подключиться к серверу.",
                "Couldn’t connect to the server.",
              )}
            </p>
            <button className="primary" onClick={() => setEntry("checking")}>
              <Icon name="reload" />
              {t("Повторить", "Try again")}
            </button>
          </>
        ) : entry === "bootstrap" ? (
          <div className="setup-help">
            <h2>{t("Вход", "Sign in")}</h2>
            <p>
              {t(
                "Откройте в Tero «Настройки → Vault». Введите адрес сервера и ключ установки, затем нажмите «Создать владельца».",
                "In Tero, open Settings → Vault. Enter the server URL and setup key, then select Create owner.",
              )}
            </p>
            <code>{location.origin}</code>
            <button
              type="button"
              className="primary"
              onClick={() => setEntry("checking")}
            >
              <Icon name="reload" />
              {t("Проверить снова", "Check again")}
            </button>
          </div>
        ) : (
          <>
            <h2>{t("Вход", "Sign in")}</h2>
            <form onSubmit={submit}>
              <div className="login-field">
                <label htmlFor="access-key">{keyLabel}</label>
                <div className="login-input">
                  <Icon name="key" />
                  <input
                    id="access-key"
                    autoComplete="off"
                    type={visible ? "text" : "password"}
                    spellCheck={false}
                    autoCapitalize="none"
                    placeholder={t("Введите ключ", "Enter your key")}
                    required
                    name="key"
                    aria-describedby="key-help"
                    aria-invalid={personal || (error === "auth" && !challenge)}
                    value={key}
                    disabled={busy}
                    onChange={(e) => {
                      setKey(e.target.value);
                      if (/^(?:my|recovery)\./i.test(e.target.value.trim()))
                        show(false);
                      setError(null);
                      setChallenge(legacy);
                    }}
                  />
                  <Reveal
                    visible={visible}
                    change={() => show(!visible)}
                    label={keyLabel}
                    ru={ru}
                  />
                </div>
                <div id="key-help" className="key-help" aria-live="polite">
                  {personal && (
                    <div className="error" role="alert">
                      {t(
                        "Этот ключ для синхронизации. Вставьте его в Tero → Vault на другом устройстве.",
                        "This key is for sync. Enter it in Tero → Vault on your other device.",
                      )}
                    </div>
                  )}
                  {t(
                    "Скопируйте ключ владельца в Tero",
                    "Copy your owner key in Tero",
                  )}
                  <strong>{t("Настройки → Vault", "Settings → Vault")}</strong>
                </div>
              </div>
              {challenge && (
                <div className="login-field">
                  <label htmlFor="auth-code">
                    {t("Код подтверждения", "Verification code")}
                  </label>
                  <div className="login-input">
                    <Icon name="lock" />
                    <input
                      id="auth-code"
                      autoFocus
                      name="code"
                      inputMode="numeric"
                      autoComplete="one-time-code"
                      maxLength={7}
                      required
                      pattern="[0-9]{3} ?[0-9]{3}"
                      placeholder={t(
                        "6 цифр из приложения",
                        "6-digit app code",
                      )}
                    />
                  </div>
                </div>
              )}
              {error && (
                <div role="alert" className="error">
                  {error === "auth"
                    ? challenge
                      ? t("Введите новый код.", "Enter a fresh code.")
                      : t(
                          "Сервер отклонил ключ. Проверьте адрес Vault и скопируйте ключ заново.",
                          "Key rejected. Check the vault URL and copy the key again.",
                        )
                    : t(
                        "Не удалось подключиться. Повторите попытку.",
                        "Couldn’t connect. Try again.",
                      )}
                </div>
              )}
              <button
                type="submit"
                className="primary"
                disabled={busy || personal || !key.trim()}
              >
                {busy
                  ? t("Подключаемся…", "Connecting…")
                  : t("Войти", "Sign in")}
                {!busy && <Icon name="arrow" />}
              </button>
            </form>
          </>
        )}
      </article>
    </div>
  );
}
