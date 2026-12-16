import { useId, useRef, type ReactNode } from "react";
import { useIndicator } from "../lib/indicator";

interface Option<T extends string> {
  value: T;
  label: ReactNode;
}

interface Props<T extends string> {
  /** Доступное имя группы для скринридеров. */
  label: string;
  options: readonly Option<T>[];
  value: T;
  onChange: (value: T) => void;
  disabled?: boolean;
}

// Сегментный переключатель (язык, тема). Внутри — настоящие radio-кнопки:
// клавиатура (Tab, стрелки) и скринридеры работают сами, без своего кода.
// Выделение — один скользящий индикатор (как в доке), а не смена фона у подписей.
export default function Segmented<T extends string>({ label, options, value, onChange, disabled = false }: Props<T>) {
  const name = useId();
  const trackRef = useRef<HTMLDivElement>(null);
  const optionRefs = useRef<Partial<Record<T, HTMLElement | null>>>({});
  const { box, animate } = useIndicator({ track: trackRef, items: optionRefs, current: value });

  return (
    <div
      className={`segmented${disabled ? " segmented--disabled" : ""}`}
      role="radiogroup"
      aria-label={label}
      ref={trackRef}
    >
      <span
        className={`segmented__indicator${animate ? " segmented__indicator--animated" : ""}`}
        style={{
          width: box ? box.w : 0,
          transform: `translateX(${box ? box.x : 0}px)`,
          opacity: box ? 1 : 0,
        }}
        aria-hidden="true"
      />
      {options.map((option) => (
        <label
          key={option.value}
          className="segmented__option"
          ref={(el) => {
            optionRefs.current[option.value] = el;
          }}
        >
          <input
            className="segmented__input"
            type="radio"
            name={name}
            value={option.value}
            checked={value === option.value}
            disabled={disabled}
            onChange={() => onChange(option.value)}
          />
          <span className="segmented__label">{option.label}</span>
        </label>
      ))}
    </div>
  );
}
