import { useNow } from "@/hooks/useNow";

export function formatTimestamp(timestamp: number, now: number): string {
	const diff = now - timestamp;

	const seconds = Math.floor(diff / 1000);
	const minutes = Math.floor(seconds / 60);
	const hours = Math.floor(minutes / 60);
	const days = Math.floor(hours / 24);

	if (seconds < 60) return "just now";
	if (minutes < 60) return `${minutes}m ago`;
	if (hours < 24) return `${hours}h ago`;
	if (days < 7) return `${days}d ago`;

	return new Date(timestamp).toLocaleDateString();
}

export function isSameDay(a: number, b: number): boolean {
	return new Date(a).toDateString() === new Date(b).toDateString();
}

export function formatDay(timestamp: number, now: number): string {
	if (isSameDay(timestamp, now)) return "Today";
	const yesterday = new Date(now);
	yesterday.setDate(yesterday.getDate() - 1);
	if (isSameDay(timestamp, yesterday.getTime())) return "Yesterday";
	return new Date(timestamp).toLocaleDateString();
}

export function DayHeading({ timestamp }: { timestamp: number }) {
	return (
		<h2 className="px-6 pt-5 pb-1.5 text-sm font-semibold">
			{formatDay(timestamp, useNow())}
		</h2>
	);
}

const CLOCK = new Intl.DateTimeFormat(undefined, {
	hour: "2-digit",
	minute: "2-digit",
});
// 5 characters on a 24-hour clock, 8 with AM/PM
const CLOCK_WIDTH = `${CLOCK.format(0).length}ch`;

export function ClockTime({
	timestamp,
	className,
}: {
	timestamp: number;
	className?: string;
}) {
	const date = new Date(timestamp);
	return (
		<time
			dateTime={date.toISOString()}
			title={date.toLocaleString()}
			className={className}
			style={{ width: CLOCK_WIDTH }}
		>
			{CLOCK.format(date)}
		</time>
	);
}

export function RelativeTime({
	timestamp,
	className,
}: {
	timestamp: number;
	className?: string;
}) {
	const now = useNow();
	const date = new Date(timestamp);
	return (
		<time
			dateTime={date.toISOString()}
			title={date.toLocaleString()}
			className={className}
		>
			{formatTimestamp(timestamp, now)}
		</time>
	);
}
