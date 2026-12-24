import { motion } from "framer-motion";

interface Props {
  on: boolean;
  onChange: (next: boolean) => void;
  label: string;
  disabled?: boolean;
}

export default function Toggle({ on, onChange, label, disabled }: Props) {
  return (
    <button
      role="switch"
      aria-checked={on}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!on)}
      className="relative h-[1.625rem] w-[2.875rem] shrink-0 rounded-full border-0 p-0 transition-colors duration-200 disabled:opacity-40"
      style={{ background: on ? "#d980f5" : "rgba(255,255,255,.14)", boxShadow: on ? "0 0 16px rgba(217,128,245,.6)" : "none" }}
    >
      <motion.span
        className="absolute top-[0.1875rem] left-[0.1875rem] block h-5 w-5 rounded-full bg-white"
        animate={{ x: on ? "1.25rem" : "0rem" }}
        transition={{ type: "spring", stiffness: 520, damping: 34 }}
      />
    </button>
  );
}
