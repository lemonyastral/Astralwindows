import { useId } from "react";
import { HOLE, RING, STAR, TIPS } from "../lib/logoPaths";

interface Props {
  size?: number;
  /** Adds the glow, light sweep and twinkling tips. */
  animated?: boolean;
  className?: string;
  style?: React.CSSProperties;
}

/** The Astral logo as real vector shapes, so it stays sharp at any size. */
export default function Logo({ size = 44, animated = true, className, style }: Props) {
  const uid = useId().replace(/[^a-zA-Z0-9]/g, "");
  const id = (n: string) => `${n}${uid}`;
  return (
    <svg
      viewBox="96 96 320 320"
      width={`${size / 16}rem`}
      height={`${size / 16}rem`}
      role="img"
      aria-label="Astral logo"
      className={className}
      style={{ display: "block", ...style }}
    >
      <defs>
        <radialGradient id={id("hole")} cx="0.72" cy="0.3" r="0.85">
          <stop offset="0" stopColor="#fff" stopOpacity="0.36" />
          <stop offset="1" stopColor="#fff" stopOpacity="0.1" />
        </radialGradient>
        <linearGradient id={id("streak")} x1="0" x2="1" y1="0" y2="0">
          <stop offset="0" stopColor="#b99cf8" stopOpacity="0" />
          <stop offset="0.5" stopColor="#d980f5" stopOpacity="0.95" />
          <stop offset="1" stopColor="#b99cf8" stopOpacity="0" />
        </linearGradient>
        <path id={id("ring")} d={RING} />
        <path id={id("star")} d={STAR} />
        <path id={id("tips")} d={TIPS} />
        <clipPath id={id("shape")}>
          <use href={`#${id("ring")}`} />
          <use href={`#${id("star")}`} />
          <use href={`#${id("tips")}`} />
        </clipPath>
        <filter id={id("blur")} x="-30%" y="-30%" width="160%" height="160%">
          <feGaussianBlur stdDeviation="14" />
        </filter>
      </defs>
      {animated && (
        <g className="a-glow" filter={`url(#${id("blur")})`} fill="#b99cf8" opacity="0.5">
          <use href={`#${id("ring")}`} />
          <use href={`#${id("star")}`} />
        </g>
      )}
      <g fill="#fff" fillRule="evenodd">
        <ellipse
          rx={HOLE.rx}
          ry={HOLE.ry}
          transform={`translate(${HOLE.cx} ${HOLE.cy}) rotate(${HOLE.angle})`}
          fill={`url(#${id("hole")})`}
        />
        <use href={`#${id("ring")}`} />
        <use className={animated ? "a-tips" : undefined} href={`#${id("tips")}`} />
        <use href={`#${id("star")}`} />
      </g>
      {animated && (
        <g clipPath={`url(#${id("shape")})`}>
          <rect className="a-shine" x="196" y="40" width="120" height="432" fill={`url(#${id("streak")})`} opacity="0.75" />
        </g>
      )}
    </svg>
  );
}
