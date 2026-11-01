/** The git branch symbol: the one drawing used everywhere (sidebar, toolbar, history labels, start page). */
export default function BranchIcon({ size = 16, strokeWidth = 1.6, ...rest }: { size?: number; strokeWidth?: number } & React.SVGProps<SVGSVGElement>) {
  return (
    <svg viewBox="0 0 20 20" width={size} height={size} fill="none" stroke="currentColor" strokeWidth={strokeWidth} strokeLinecap="round" strokeLinejoin="round" aria-hidden {...rest}>
      <circle cx="5.5" cy="4.5" r="1.8" />
      <circle cx="5.5" cy="15.5" r="1.8" />
      <circle cx="14.5" cy="8" r="1.8" />
      <path d="M5.5 6.3v7.4M14.5 9.8c0 3-9 1.5-9 4" />
    </svg>
  );
}
