import { Copy, ExternalLink, LoaderCircle, Send } from "lucide-react";
import { memo, useCallback, useState } from "react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { classifyError } from "@/lib/error-classification";
import { isTauri, notificationsApi } from "@/lib/tauri";
import { cn } from "@/lib/utils";
import type { NotificationAction } from "@/types/ntfy";

const ICONS = { view: ExternalLink, http: Send, copy: Copy } as const;

interface NotificationActionsProps {
	notificationId: string;
	actions: NotificationAction[];
	/** Underlined text instead of bordered buttons. */
	plain?: boolean;
}

export const NotificationActions = memo(function NotificationActions({
	notificationId,
	actions,
	plain = false,
}: NotificationActionsProps) {
	const [running, setRunning] = useState<ReadonlySet<string>>(new Set());

	const handleClick = useCallback(
		async (e: React.MouseEvent, action: NotificationAction) => {
			e.stopPropagation();
			if (!isTauri()) {
				if (action.action === "view" && action.url) {
					window.open(action.url, "_blank", "noopener,noreferrer");
				}
				return;
			}

			setRunning((prev) => new Set(prev).add(action.id));
			try {
				await notificationsApi.runAction(notificationId, action.id);
				if (action.action === "copy") toast.success("Copied");
			} catch (err) {
				const url = action.action === "view" ? action.url : null;
				toast.error(classifyError(err).userMessage, {
					action: url
						? {
								label: "Copy URL",
								onClick: () => {
									navigator.clipboard.writeText(url);
									toast.success("URL copied to clipboard");
								},
							}
						: undefined,
				});
				console.error("[Action error]", err);
			} finally {
				setRunning((prev) => {
					const next = new Set(prev);
					next.delete(action.id);
					return next;
				});
			}
		},
		[notificationId],
	);

	// broadcast and other types this app can't run are hidden
	const supported = actions.filter((a) => a.action !== "unknown");
	if (supported.length === 0) return null;

	return (
		<div
			className={cn("flex flex-wrap", plain ? "gap-4 mt-1.5" : "gap-2 mt-4")}
		>
			{supported.map((action) => {
				const Icon = ICONS[(action.action ?? "view") as keyof typeof ICONS];
				return (
					<Button
						key={action.id}
						variant={plain ? "link" : action.clear ? "ghost" : "outline"}
						size="sm"
						className={
							plain
								? "relative h-7 px-0 has-[>svg]:px-0 text-foreground font-semibold underline decoration-2 decoration-border hover:decoration-current"
								: "h-8 text-xs gap-1.5 transition-all duration-150 hover:bg-accent hover:shadow-sm active:scale-95"
						}
						disabled={running.has(action.id)}
						onClick={(e) => handleClick(e, action)}
					>
						{running.has(action.id) ? (
							<LoaderCircle className="h-3 w-3 animate-spin" />
						) : plain ? null : (
							<Icon className="h-3 w-3" />
						)}
						{action.label}
					</Button>
				);
			})}
		</div>
	);
});
