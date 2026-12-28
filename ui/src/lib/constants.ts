import type { MessageLayout } from "@/types/ntfy";

/** Layouts that show one line per message, so the compact view settings don't apply. */
export function isAlwaysCollapsed(layout: MessageLayout): boolean {
	return layout === "inbox";
}

export const PRIORITY_CONFIG: Record<
	number,
	{
		label: string;
		borderClass: string;
		badgeClass: string;
		/** Priority as plain text or a bare icon, readable on every theme. */
		textClass: string;
	}
> = {
	1: {
		label: "Min",
		borderClass: "border-l-muted-foreground/30",
		badgeClass: "bg-muted text-muted-foreground border-muted hover:bg-muted/80",
		textClass: "text-muted-foreground",
	},
	2: {
		label: "Low",
		borderClass: "border-l-blue-500",
		badgeClass:
			"bg-blue-500/20 text-blue-500 border-blue-500/30 hover:bg-blue-500/30",
		textClass: "text-muted-foreground",
	},
	3: {
		label: "Default",
		borderClass: "",
		badgeClass: "",
		textClass: "",
	},
	4: {
		label: "High",
		borderClass: "border-l-orange-500",
		badgeClass:
			"bg-orange-500/20 text-orange-500 border-orange-500/30 hover:bg-orange-500/30",
		textClass: "text-orange-700 dark:text-orange-400",
	},
	5: {
		label: "Urgent",
		borderClass: "border-l-red-500",
		badgeClass:
			"bg-red-500/20 text-red-500 border-red-500/30 hover:bg-red-500/30",
		textClass: "text-red-700 dark:text-red-400",
	},
} as const;
