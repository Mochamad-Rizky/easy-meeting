import { useEffect, useId, useRef, useState, type ButtonHTMLAttributes, type KeyboardEvent, type ReactNode } from "react";
import { CircleAlert, Info, TriangleAlert, X, type LucideIcon } from "lucide-react";
import { useI18n } from "../i18n";
import type { AppError } from "../lib/api";
import { formatAccelerator } from "../lib/format";

type ButtonVariant = "secondary" | "primary" | "destructive" | "plain";

export function Button({
  variant = "secondary",
  large,
  icon: Icon,
  loading,
  children,
  className,
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: ButtonVariant; large?: boolean; icon?: LucideIcon; loading?: boolean }) {
  const cls = ["btn", variant !== "secondary" && `btn-${variant}`, large && "btn-lg", !children && "btn-icon", className]
    .filter(Boolean)
    .join(" ");
  return (
    <button type="button" className={cls} disabled={rest.disabled || loading} aria-busy={loading || undefined} {...rest}>
      {loading ? <span className="spinner" aria-hidden /> : Icon && <Icon size={16} strokeWidth={1.5} aria-hidden />}
      {children}
    </button>
  );
}

export interface SegOption<T extends string> {
  value: T;
  label: string;
  disabled?: boolean;
  title?: string;
}

/** Mutually exclusive choice that applies immediately (radiogroup, arrow keys move). */
export function Segmented<T extends string>({
  options,
  value,
  onChange,
  label,
}: {
  options: SegOption<T>[];
  value: T;
  onChange: (v: T) => void;
  label: string;
}) {
  const refs = useRef<(HTMLButtonElement | null)[]>([]);
  const onKey = (e: KeyboardEvent, i: number) => {
    const dir = e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 0;
    if (!dir) return;
    e.preventDefault();
    for (let n = 1; n <= options.length; n++) {
      const j = (i + dir * n + options.length) % options.length;
      if (!options[j].disabled) {
        refs.current[j]?.focus();
        onChange(options[j].value);
        return;
      }
    }
  };
  return (
    <div className="segmented" role="radiogroup" aria-label={label}>
      {options.map((o, i) => (
        <button
          key={o.value}
          ref={(el) => {
            refs.current[i] = el;
          }}
          type="button"
          role="radio"
          aria-checked={o.value === value}
          tabIndex={o.value === value ? 0 : -1}
          disabled={o.disabled}
          title={o.title}
          onClick={() => onChange(o.value)}
          onKeyDown={(e) => onKey(e, i)}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}

export function Toggle({ checked, onChange, label, disabled }: { checked: boolean; onChange: (v: boolean) => void; label: string; disabled?: boolean }) {
  return (
    <button type="button" role="switch" className="switch" aria-checked={checked} aria-label={label} disabled={disabled} onClick={() => onChange(!checked)} />
  );
}

export function Group({ title, children, padded }: { title?: string; children: ReactNode; padded?: boolean }) {
  return (
    <section className="group">
      {title && <h2>{title}</h2>}
      <div className={`group-box${padded ? " group-pad" : ""}`}>{children}</div>
    </section>
  );
}

/** Settings row: label and hint on the left, control on the right. */
export function SRow({ label, hint, children, id }: { label: ReactNode; hint?: ReactNode; children?: ReactNode; id?: string }) {
  return (
    <div className="srow">
      <div className="srow-label">
        <span id={id}>{label}</span>
        {hint && <p className="hint">{hint}</p>}
      </div>
      <div className="row">{children}</div>
    </div>
  );
}

export type Tone = "neutral" | "live" | "warn" | "danger" | "ai";

export function Badge({ tone = "neutral", children }: { tone?: Tone; children: ReactNode }) {
  return <span className={`badge ${tone}`}>{children}</span>;
}

const BANNER_ICON: Record<"info" | "warn" | "danger", LucideIcon> = { info: Info, warn: TriangleAlert, danger: CircleAlert };

export function Banner({
  tone = "info",
  title,
  children,
  actions,
  onClose,
}: {
  tone?: "info" | "warn" | "danger";
  title: string;
  children?: ReactNode;
  actions?: ReactNode;
  onClose?: () => void;
}) {
  const { t } = useI18n();
  const Icon = BANNER_ICON[tone];
  return (
    <div className={`banner ${tone}`} role={tone === "danger" ? "alert" : "status"}>
      <Icon size={16} strokeWidth={1.5} aria-hidden />
      <span className="banner-title">{title}</span>
      {onClose && <Button variant="plain" className="banner-close" icon={X} aria-label={t("common.close")} title={t("common.close")} onClick={onClose} />}
      {children && <div className="banner-body">{children}</div>}
      {actions && <div className="banner-actions">{actions}</div>}
    </div>
  );
}

/** Localized message for a backend error, with the technical detail behind a disclosure. */
export function ErrorBanner({ error, onClose, actions }: { error: AppError; onClose?: () => void; actions?: ReactNode }) {
  const { t } = useI18n();
  const [open, setOpen] = useState(false);
  const [copied, copy] = useCopy();
  return (
    <Banner tone="danger" title={t(`errors.${error.code}`)} onClose={onClose} actions={
      <>
        {actions}
        {error.detail && (
          <Button variant="plain" aria-expanded={open} onClick={() => setOpen(!open)}>
            {t("common.details")}
          </Button>
        )}
        {open && (
          <Button variant="plain" onClick={() => copy(`${error.code}: ${error.detail}`)}>
            {copied ? t("common.copied") : t("common.copyDetails")}
          </Button>
        )}
      </>
    }>
      {open && <pre className="details selectable">{error.detail}</pre>}
    </Banner>
  );
}

/** Copy to the clipboard; the flag stays true for 1.5 s for feedback. */
export function useCopy(): [boolean, (text: string) => void] {
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const t = setTimeout(() => setCopied(false), 1500);
    return () => clearTimeout(t);
  }, [copied]);
  return [copied, (text) => navigator.clipboard.writeText(text).then(() => setCopied(true), console.error)];
}

export function Keycap({ accelerator }: { accelerator: string }) {
  return <kbd>{formatAccelerator(accelerator)}</kbd>;
}

/** Modal confirmation for destructive actions (UI spec §3.7). Esc cancels. */
export function Confirm({
  open,
  title,
  body,
  confirmLabel,
  destructive,
  onConfirm,
  onCancel,
}: {
  open: boolean;
  title: string;
  body: string;
  confirmLabel: string;
  destructive?: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const { t } = useI18n();
  const titleId = useId();
  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (open && !d.open) d.showModal();
    if (!open && d.open) d.close();
  }, [open]);
  return (
    <dialog ref={ref} className="confirm" aria-labelledby={titleId} onCancel={(e) => { e.preventDefault(); onCancel(); }}>
      <h2 id={titleId}>{title}</h2>
      <p>{body}</p>
      <div className="row">
        <Button onClick={onCancel}>{t("common.cancel")}</Button>
        <Button variant={destructive ? "destructive" : "primary"} onClick={onConfirm} autoFocus>
          {confirmLabel}
        </Button>
      </div>
    </dialog>
  );
}

export interface ToastState {
  text: string;
  action?: { label: string; run: () => void };
}

/** Success-only toast, 3 s (errors use banners, UI spec X8). */
export function Toast({ toast, onDone }: { toast: ToastState | null; onDone: () => void }) {
  useEffect(() => {
    if (!toast) return;
    const t = setTimeout(onDone, 3000);
    return () => clearTimeout(t);
  }, [toast, onDone]);
  if (!toast) return null;
  return (
    <div className="toast" role="status">
      <span>{toast.text}</span>
      {toast.action && (
        <Button variant="plain" onClick={toast.action.run}>
          {toast.action.label}
        </Button>
      )}
    </div>
  );
}

/** Button with a small dropdown menu; closes on Esc or outside click. */
export function MenuButton({ label, icon, items, disabled }: { label: string; icon?: LucideIcon; items: { label: string; run: () => void }[]; disabled?: boolean }) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => !ref.current?.contains(e.target as Node) && setOpen(false);
    document.addEventListener("mousedown", close);
    return () => document.removeEventListener("mousedown", close);
  }, [open]);
  return (
    <div className="menu-anchor" ref={ref} onKeyDown={(e) => e.key === "Escape" && setOpen(false)}>
      <Button icon={icon} aria-haspopup="menu" aria-expanded={open} disabled={disabled} onClick={() => setOpen(!open)}>
        {label}
      </Button>
      {open && (
        <div className="menu" role="menu">
          {items.map((it) => (
            <button
              key={it.label}
              role="menuitem"
              type="button"
              onClick={() => {
                setOpen(false);
                it.run();
              }}
            >
              {it.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
