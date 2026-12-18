import { animate, useReducedMotion } from "framer-motion";
import { useEffect, useRef, useState } from "react";

export default function AnimatedNumber({ value, decimals = 0 }: { value: number; decimals?: number }) {
  const reduce = useReducedMotion();
  const [shown, setShown] = useState(value);
  const prev = useRef(value);
  useEffect(() => {
    if (reduce) {
      setShown(value);
      prev.current = value;
      return;
    }
    const controls = animate(prev.current, value, { duration: 0.6, ease: "easeOut", onUpdate: setShown });
    prev.current = value;
    return () => controls.stop();
  }, [value, reduce]);
  return <>{shown.toFixed(decimals)}</>;
}
