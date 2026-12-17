import React, { useEffect, useState } from "react";
import { Icon } from "./icons";
import { Secret } from "./login";

type Props = {
  ru: boolean;
  user: number | null;
  busy: boolean;
  save: (token: string) => Promise<{ pair: string }>;
  read: (signal: AbortSignal) => Promise<number | null>;
  update: (user: number | null) => void;
};

export function TelegramPanel({ ru, user, busy, save, read, update }: Props) {
  const t = (a: string, b: string) => (ru ? a : b);
  const [pair, setPair] = useState<{ command: string; until: number } | null>(
    null,
  );
  const [seconds, setSeconds] = useState(0);
  const [editing, edit] = useState(false);
  const [saving, setSaving] = useState(false);
  const [failed, setFailed] = useState(false);
  const [unreachable, setUnreachable] = useState(false);
  const [expired, setExpired] = useState(false);
  const linked = user != null;
  useEffect(() => {
    if (!linked) return;
    setPair(null);
    setExpired(false);
    setUnreachable(false);
  }, [linked]);
  useEffect(() => {
    if (!pair) return;
    const tick = () => {
      const remaining = Math.ceil((pair.until - Date.now()) / 1000);
      if (remaining <= 0) {
        setPair(null);
        setExpired(true);
      } else setSeconds(remaining);
    };
    tick();
    const id = window.setInterval(tick, 1000);
    return () => clearInterval(id);
  }, [pair]);
  useEffect(() => {
    if (saving || editing) return;
    let timer: number | undefined;
    let stopped = false;
    let pending: AbortController | undefined;
    const refresh = async () => {
      if (pending || stopped) return;
      clearTimeout(timer);
      pending = new AbortController();
      const timeout = window.setTimeout(() => pending?.abort(), 10000);
      try {
        const id = await read(pending.signal);
        if (!stopped) {
          setUnreachable(false);
          update(id);
          if (id != null) return;
        }
      } catch {
        if (!stopped) setUnreachable(true);
      } finally {
        clearTimeout(timeout);
        pending = undefined;
      }
      if (!stopped && pair) timer = window.setTimeout(refresh, 3000);
    };
    void refresh();
    window.addEventListener("focus", refresh);
    return () => {
      stopped = true;
      clearTimeout(timer);
      pending?.abort();
      window.removeEventListener("focus", refresh);
    };
  }, [pair, editing, saving, read, update]);

  async function submit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (saving || busy) return;
    const form = event.currentTarget;
    const token = String(new FormData(form).get("token") ?? "").trim();
    setFailed(false);
    setSaving(true);
    try {
      const started = Date.now();
      const { pair: code } = await save(token);
      form.reset();
      update(null);
      setExpired(false);
      setUnreachable(false);
      setPair({ command: "/start " + code, until: started + 300000 });
      edit(false);
    } catch {
      setFailed(true);
    } finally {
      setSaving(false);
    }
  }

  return (
    <article className="telegram-panel">
      <h2 role="status">
        <Icon name={linked ? "state-ok" : pair ? "clock" : "paperplane"} />
        {linked
          ? t("Telegram подключён", "Telegram connected")
          : pair
            ? t("Ждём команду в Telegram", "Waiting for your Telegram command")
            : t("Подключить бота", "Connect a bot")}
      </h2>
      {unreachable && (
        <p role="alert" className="error">
          {t(
            "Не удалось обновить статус. Проверьте соединение и нажмите «Обновить».",
            "Couldn’t check the status. Check your connection and select Refresh.",
          )}
        </p>
      )}
      {linked && (
        <p>
          {t(
            "Уведомления и запросы на восстановление будут приходить в личный чат с ботом.",
            "Alerts and recovery requests will go to your private chat with the bot.",
          )}{" "}
          <span>Telegram ID · {user}</span>
        </p>
      )}
      {pair && !linked && !editing && (
        <>
          <Secret
            ru={ru}
            value={pair.command}
            label={t("Команда для привязки", "Pairing command")}
            hint={t(
              "Скопируйте всю команду и отправьте её боту в личном чате. Статус обновится автоматически.",
              "Copy the entire command and send it in a private chat with your bot. This page will update automatically.",
            )}
          />
          <p className="pair-time">
            {t("Осталось", "Time left")} {Math.floor(seconds / 60)}:
            {String(seconds % 60).padStart(2, "0")}
          </p>
          <p>
            {t(
              "Если бот молчит, проверьте, что открыли нужного бота и отправили команду вместе с кодом.",
              "If there’s no reply, check the bot you opened and send the command with its code.",
            )}
          </p>
        </>
      )}
      {expired && !linked && (
        <p role="alert">
          {t(
            "Срок действия команды истёк. Если вы уже отправили её, обновите статус. Иначе получите новую команду.",
            "This command expired. Refresh the status if you sent it, or get a new command.",
          )}
        </p>
      )}
      {(linked || pair) && !editing ? (
        <button onClick={() => edit(true)} disabled={busy}>
          {linked
            ? t("Сменить бота", "Change bot")
            : t("Получить новую команду", "Get a new command")}
        </button>
      ) : (
        <form onSubmit={submit}>
          <p>
            {linked
              ? t(
                  "После сохранения текущий аккаунт отключится. Привяжите новый аккаунт, чтобы снова получать уведомления.",
                  "Saving disconnects the current account. Link the new account to resume notifications.",
                )
              : t(
                  "Введите токен из @BotFather. Затем отправьте полученную команду боту.",
                  "Enter the token from @BotFather, then send the pairing command to your bot.",
                )}
          </p>
          <label>
            {t("Токен бота", "Bot token")}
            <span className="control">
              <Icon name="key" />
              <input
                required
                name="token"
                autoComplete="off"
                type="password"
                readOnly={saving}
                pattern="\s*[0-9]+:[A-Za-z0-9_\-]+\s*"
              />
            </span>
          </label>
          {failed && (
            <p role="alert" className="error">
              {t(
                "Не удалось получить команду. Проверьте токен и подключение.",
                "Couldn’t get a command. Check the token and connection.",
              )}
            </p>
          )}
          <div className="line">
            <button className="primary" disabled={saving || busy}>
              {t("Получить команду", "Get command")}
            </button>
            {editing && (
              <button
                type="button"
                disabled={saving}
                onClick={() => {
                  edit(false);
                  setFailed(false);
                }}
              >
                {t("Отмена", "Cancel")}
              </button>
            )}
          </div>
        </form>
      )}
    </article>
  );
}
