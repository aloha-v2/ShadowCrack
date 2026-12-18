import { useId, type ReactNode } from "react";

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
// Равные ячейки сетки позволяют сдвигать фон без замеров DOM и анимации ширины.
export default function Segmented<T extends string>({
  label,
  options,
  value,
  onChange,
  disabled = false,
}: Props<T>) {
  const name = useId();
  const index = options.findIndex((option) => option.value === value);

  return (
    <div
      className={`segmented${disabled ? " segmented--disabled" : ""}`}
      role="radiogroup"
      aria-label={label}
    >
      {index >= 0 && (
        <span
          className="segmented__indicator"
          style={{ transform: `translateX(calc(${index} * (100% + var(--segment-gap))))` }}
          aria-hidden="true"
        />
      )}
      {options.map((option) => (
        <label key={option.value} className="segmented__option">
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
