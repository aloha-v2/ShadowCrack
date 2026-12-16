import { useCallback, useEffect, useLayoutEffect, useState, type MutableRefObject, type RefObject } from "react";

/** Положение индикатора: отступ от начала дорожки и ширина элемента, на котором он стоит. */
export interface IndicatorBox {
  x: number;
  w: number;
}

interface Props<K extends string, E extends HTMLElement> {
  /** Дорожка, по которой ездит индикатор: при изменении её размера положение пересчитывается. */
  track: RefObject<HTMLElement>;
  /** Элементы дорожки, между которыми ездит индикатор. */
  items: MutableRefObject<Partial<Record<K, E | null>>>;
  /** Ключ элемента, на котором индикатор стоит сейчас. */
  current: K;
}

interface State {
  /** `null`, пока элемент не измерен: индикатор скрыт. */
  box: IndicatorBox | null;
  /** Индикатор уже показан: с этого момента его перемещения анимируются (transition в CSS). */
  animate: boolean;
}

/**
 * Скользящий индикатор: один фон ездит между элементами (кнопки дока, варианты переключателя)
 * вместо мгновенной смены фона у каждого. Положение берётся из раскладки (offsetLeft / offsetWidth)
 * сразу после рендера: при первом показе индикатор оказывается на месте без анимации,
 * а при смене элемента плавно переезжает.
 */
export function useIndicator<K extends string, E extends HTMLElement>({
  track,
  items,
  current,
}: Props<K, E>): State {
  const [box, setBox] = useState<IndicatorBox | null>(null);
  const [animate, setAnimate] = useState(false);

  const measure = useCallback((): void => {
    const el = items.current[current];
    if (!el) {
      setBox(null);
      return;
    }
    setBox((prev) =>
      prev && prev.x === el.offsetLeft && prev.w === el.offsetWidth
        ? prev
        : { x: el.offsetLeft, w: el.offsetWidth },
    );
  }, [items, current]);

  // Сразу после рендера, до отрисовки: индикатор на месте активного элемента.
  // Зависимости обязательны: эффект с setState и без зависимостей зацикливается — React не всегда
  // отбрасывает установку того же значения и перерисовывает компонент, эффект запускается снова.
  useLayoutEffect(measure, [measure]);

  // Первый показ — без анимации, чтобы индикатор не «выезжал» из угла.
  useEffect(() => {
    if (box && !animate) {
      const id = window.requestAnimationFrame(() => setAnimate(true));
      return () => window.cancelAnimationFrame(id);
    }
    return undefined;
  }, [box, animate]);

  // Ширина элементов меняется вместе со шрифтом/языком — пересчитываем при изменении размера дорожки.
  useEffect(() => {
    const el = track.current;
    if (!el || typeof ResizeObserver === "undefined") {
      return undefined;
    }
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, [track, measure]);

  return { box, animate };
}
