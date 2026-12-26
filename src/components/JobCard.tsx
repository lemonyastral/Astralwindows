import { motion } from "framer-motion";
import type { Job } from "../lib/types";

/** Long work that goes on in the background, on every page. */
export default function JobCard({ job, right, onStop, onClose }: { job: Job; right: string; onStop: () => void; onClose: () => void }) {
  return (
    <motion.section
      role="status"
      aria-label={job.title}
      initial={{ opacity: 0, y: 20 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, y: 12 }}
      className="fixed bottom-6 z-30 w-[25rem] max-w-[calc(100vw-22rem)] rounded-2xl border border-accent/40 bg-[rgba(14,15,22,.97)] px-5 py-4 text-[0.8438rem] shadow-2xl"
      style={{ right }}
    >
      <div className="flex items-center justify-between gap-3">
        <h2 className="font-display text-[0.9375rem] font-semibold">{job.title}</h2>
        {job.running ? job.can_stop && <button className="btn px-3 py-1.5 text-[0.75rem]" onClick={onStop}>Stop</button> : <button className="btn px-3 py-1.5 text-[0.75rem]" onClick={onClose}>Close</button>}
      </div>
      {job.running ? (
        <>
          <p className="mt-1 text-mute">{job.step || "Starting"}</p>
          <div className="mt-3 h-1.5 overflow-hidden rounded-full bg-white/10" role="progressbar" aria-label={job.title} aria-valuemin={0} aria-valuemax={100} aria-valuenow={job.percent === null ? undefined : Math.round(job.percent)}>
            {job.percent === null ? <div className="job-wait h-full w-1/3 rounded-full bg-accent" /> : <div className="h-full rounded-full bg-accent transition-[width] duration-500" style={{ width: `${job.percent}%` }} />}
          </div>
          <p className="mt-2 text-[0.75rem] text-dim">{job.percent === null ? "You can keep using Astral." : `${Math.round(job.percent)}%`}</p>
        </>
      ) : (
        <p className="mt-1 leading-relaxed" style={{ color: job.error ? "#ffc27a" : "var(--color-mute)" }}>{job.error ?? job.done}</p>
      )}
    </motion.section>
  );
}
