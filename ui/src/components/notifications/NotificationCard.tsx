import { Copy, EyeOff, Hash } from "lucide-react";
import {
	lazy,
	memo,
	type ReactNode,
	Suspense,
	useCallback,
	useState,
} from "react";
import { toast } from "sonner";
import { ErrorBoundary } from "@/components/common/ErrorBoundary";
import { Card, CardContent } from "@/components/ui/card";
import {
	Collapsible,
	CollapsibleContent,
	CollapsibleTrigger,
} from "@/components/ui/collapsible";
import {
	ContextMenu,
	ContextMenuContent,
	ContextMenuItem,
	ContextMenuTrigger,
} from "@/components/ui/context-menu";
import { PRIORITY_CONFIG } from "@/lib/constants";
import { isTauri } from "@/lib/tauri";
import { cn } from "@/lib/utils";
import type {
	MessageLayout,
	Notification as NotificationType,
} from "@/types/ntfy";
import { IgnoreRuleDialog } from "./IgnoreRuleDialog";
import { NotificationActions } from "./NotificationActions";

const MarkdownContent = lazy(() =>
	import("./MarkdownContent").then((m) => ({ default: m.MarkdownContent })),
);

import { NotificationAttachments } from "./NotificationAttachments";
import { NotificationHeader } from "./NotificationHeader";
import { NotificationRow } from "./NotificationRow";
import { NotificationTags } from "./NotificationTags";
import { PlainContent } from "./PlainContent";

interface NotificationCardProps {
	notification: NotificationType;
	layout: MessageLayout;
	/** The message above is from the same topic. */
	continuesTopic: boolean;
	topicName?: string;
	onMarkAsRead?: (id: string) => void;
	onDelete?: (id: string) => void;
	onToggleFavorite?: (id: string) => void;
	isCollapsible?: boolean;
	isExpanded?: boolean;
	onExpandedChange?: (id: string, expanded: boolean) => void;
}

interface CardFrameProps {
	children: ReactNode;
	borderColor: string;
	isUnread: boolean;
	onClick?: () => void;
}

function CardFrame({
	children,
	borderColor,
	isUnread,
	onClick,
}: CardFrameProps) {
	return (
		<Card
			className={cn(
				"group transition-colors hover:bg-accent/50 border-l-4 py-3 gap-2",
				borderColor,
				isUnread && "bg-accent/20",
				onClick && "cursor-pointer",
			)}
			onClick={onClick}
		>
			<CardContent>{children}</CardContent>
		</Card>
	);
}

export const NotificationCard = memo(function NotificationCard({
	notification,
	layout,
	continuesTopic,
	topicName,
	onMarkAsRead,
	onDelete,
	onToggleFavorite,
	isCollapsible = false,
	isExpanded = true,
	onExpandedChange,
}: NotificationCardProps) {
	const borderColor = PRIORITY_CONFIG[notification.priority].borderClass;
	const [ignoreDialogOpen, setIgnoreDialogOpen] = useState(false);

	const handleClick = useCallback(() => {
		onMarkAsRead?.(notification.id);
	}, [onMarkAsRead, notification.id]);

	const handleCopyTitle = useCallback(async () => {
		try {
			await navigator.clipboard.writeText(notification.title);
			toast.success("Title copied to clipboard");
		} catch (_error) {
			toast.error("Failed to copy title to clipboard");
		}
	}, [notification.title]);

	const handleCopyContent = useCallback(async () => {
		try {
			await navigator.clipboard.writeText(notification.message);
			toast.success("Content copied to clipboard");
		} catch (_error) {
			toast.error("Failed to copy content to clipboard");
		}
	}, [notification.message]);

	const handleExpandedChange = useCallback(
		(expanded: boolean) => {
			onExpandedChange?.(notification.id, expanded);
			if (expanded) {
				onMarkAsRead?.(notification.id);
			}
		},
		[onExpandedChange, onMarkAsRead, notification.id],
	);

	const title = [notification.emojis.join(""), notification.title]
		.filter(Boolean)
		.join(" ");

	const message = !notification.message ? null : notification.markdown ? (
		// Senders control this text: if it breaks the parser, show it as sent
		<ErrorBoundary fallback={<PlainContent content={notification.message} />}>
			<Suspense fallback={<span>{notification.message}</span>}>
				<MarkdownContent content={notification.message} />
			</Suspense>
		</ErrorBoundary>
	) : (
		<PlainContent content={notification.message} />
	);

	let content: ReactNode;
	if (layout !== "cards") {
		content = (
			<div>
				<NotificationRow
					layout={layout}
					notification={notification}
					title={title}
					message={message}
					topicName={topicName}
					continuesTopic={continuesTopic}
					isCollapsible={isCollapsible}
					isExpanded={isExpanded}
					onExpandedChange={handleExpandedChange}
					onClick={handleClick}
					onToggleFavorite={onToggleFavorite}
					onDelete={onDelete}
				/>
			</div>
		);
	} else {
		const topicBadge = topicName && (
			<div className="flex items-center gap-1 text-xs text-muted-foreground mb-2">
				<Hash className="h-3 w-3" />
				<span>{topicName}</span>
			</div>
		);

		const header = (
			<NotificationHeader
				title={title}
				icon={notification.icon}
				click={notification.click}
				timestamp={notification.timestamp}
				priority={notification.priority}
				read={notification.read}
				showChevron={isCollapsible}
				isExpanded={isExpanded}
				isFavorite={notification.isFavorite}
				onToggleFavorite={
					onToggleFavorite ? () => onToggleFavorite(notification.id) : undefined
				}
				onDelete={onDelete ? () => onDelete(notification.id) : undefined}
			/>
		);

		const details = (
			<>
				{message && (
					<div className="mt-2 text-sm text-muted-foreground selectable">
						{message}
					</div>
				)}
				<NotificationTags tags={notification.tags} />
				<NotificationAttachments attachments={notification.attachments} />
				<NotificationActions
					notificationId={notification.id}
					actions={notification.actions}
				/>
			</>
		);

		content = isCollapsible ? (
			<Collapsible open={isExpanded} onOpenChange={handleExpandedChange}>
				<Card
					className={cn(
						"group transition-colors hover:bg-accent/50 border-l-4 py-0",
						borderColor,
						!notification.read && "bg-accent/20",
					)}
				>
					<div className="relative px-6 py-4">
						{/* Lies over the header instead of wrapping it: the header has buttons */}
						<CollapsibleTrigger
							aria-label={notification.title || "Message details"}
							className="absolute inset-0 cursor-pointer"
						/>
						{topicBadge}
						{header}
					</div>
					<CollapsibleContent className="collapsible-content overflow-hidden">
						<div className="px-6 pb-4">{details}</div>
					</CollapsibleContent>
				</Card>
			</Collapsible>
		) : (
			<div>
				<CardFrame
					borderColor={borderColor}
					isUnread={!notification.read}
					onClick={handleClick}
				>
					{topicBadge}
					{header}
					{details}
				</CardFrame>
			</div>
		);
	}

	return (
		<>
			<ContextMenu>
				<ContextMenuTrigger asChild>{content}</ContextMenuTrigger>
				<ContextMenuContent>
					<ContextMenuItem
						disabled={!notification.title}
						onClick={handleCopyTitle}
					>
						<Copy />
						Copy title
					</ContextMenuItem>
					<ContextMenuItem
						disabled={!notification.message}
						onClick={handleCopyContent}
					>
						<Copy />
						Copy content
					</ContextMenuItem>
					{isTauri() ? (
						<ContextMenuItem
							disabled={!notification.title}
							onClick={() => setIgnoreDialogOpen(true)}
						>
							<EyeOff />
							Ignore similar
						</ContextMenuItem>
					) : null}
				</ContextMenuContent>
			</ContextMenu>
			{isTauri() ? (
				<IgnoreRuleDialog
					notification={notification}
					open={ignoreDialogOpen}
					onOpenChange={setIgnoreDialogOpen}
				/>
			) : null}
		</>
	);
});
