import Stage from "./Stage";

export function PageHeader({ title, sub, children }: { title: string; sub?: React.ReactNode; children?: React.ReactNode }) {
  return <Stage low title={title} sub={sub}>{children}</Stage>;
}
