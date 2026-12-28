import { useVirtualizer } from "@tanstack/react-virtual";
import { CheckCheck, Eye, EyeOff, Hash, Inbox, Star } from "lucide-react";
import {
	memo,
	type ReactNode,
	useCallback,
	useMemo,
	useRef,
	useState,
} from "react";
import { Button } from "@/components/ui/button";
import {
	Tooltip,
	TooltipContent,
	TooltipProvider,
	TooltipTrigger,
} from "@/components/ui/tooltip";
import { useTauriEvent } from "@/hooks/useTauriEvent";
import { isAlwaysCollapsed } from "@/lib/constants";
import { notificationsApi } from "@/lib/tauri";
import { cn } from "@/lib/utils";
import { events } from "@/types/bindings";
import type {
	MessageLayout,
	Notification as NotificationType,
	Subscription,
} from "@/types/ntfy";
import { EmptyState } from "./EmptyState";
import { NotificationCard } from "./NotificationCard";
import { DayHeading, isSameDay } from "./RelativeTime";

interface NotificationListHeaderProps {
	icon: ReactNode;
	title: string;
	unreadCount: number;
	onMarkAllAsRead: () => void;
	showIgnored: boolean;
	onShowIgnoredChange: (show: boolean) => void;
	hasIgnored: boolean;
}

const NotificationListHeader = memo(function NotificationListHeader({
	icon,
	title,
	unreadCount,
	onMarkAllAsRead,
	showIgnored,
	onShowIgnoredChange,
	hasIgnored,
}: NotificationListHeaderProps) {
	return (
		<div className="flex items-center justify-between px-6 py-4 border-b border-border">
			<div className="flex items-center gap-2">
				{icon}
				<h1 className="text-lg font-semibold">{title}</h1>
				{unreadCount > 0 ? (
					<span className="text-sm text-muted-foreground">
						({unreadCount} unread)
					</span>
				) : null}
			</div>
			<div className="flex items-center gap-2">
				{hasIgnored ? (
					<Button
						variant="ghost"
						size="sm"
						onClick={() => onShowIgnoredChange(!showIgnored)}
					>
						{showIgnored ? (
							<EyeOff className="h-4 w-4" />
						) : (
							<Eye className="h-4 w-4" />
						)}
						{showIgnored ? "Hide ignored" : "Show ignored"}
					</Button>
				) : null}
				{unreadCount > 0 ? (
					<TooltipProvider>
						<Tooltip>
							<TooltipTrigger asChild>
								<Button
									variant="ghost"
									size="sm"
									className="gap-2"
									onClick={onMarkAllAsRead}
								>
									<CheckCheck className="h-4 w-4" />
									Mark all read
								</Button>
							</TooltipTrigger>
							<TooltipContent>
								<p>Mark all notifications as read</p>
							</TooltipContent>
						</Tooltip>
					</TooltipProvider>
				) : null}
			</div>
		</div>
	);
});

function getHeaderIcon(
	isFavoritesView: boolean,
	isAllView: boolean,
): ReactNode {
	if (isFavoritesView) return <Star className="h-5 w-5 text-yellow-500" />;
	if (isAllView) return <Inbox className="h-5 w-5 text-muted-foreground" />;
	return <Hash className="h-5 w-5 text-muted-foreground" />;
}

/** First guess at a row's height, until it is measured. */
const ESTIMATED_HEIGHT: Record<MessageLayout, number> = {
	cards: 120,
	tickets: 130,
	notes: 100,
	logbook: 90,
	inbox: 40,
	chat: 70,
};

/** Layouts that need space around and between the messages. */
const BOXED_LAYOUTS: ReadonlySet<MessageLayout> = new Set([
	"cards",
	"tickets",
	"notes",
]);

const EMPTY_SUBSCRIPTIONS: Subscription[] = [];

interface NotificationListProps {
	subscription: Subscription | null;
	subscriptions?: Subscription[];
	notifications: NotificationType[];
	onMarkAsRead: (id: string) => void;
	onMarkAllAsRead: () => void;
	onDelete: (id: string) => void;
	onToggleFavorite?: (id: string) => void;
	onExpandedChange?: (id: string, expanded: boolean) => void;
	layout: MessageLayout;
	compactView?: boolean;
	isFavoritesView?: boolean;
}

export const NotificationList = memo(function NotificationList({
	subscription,
	subscriptions = EMPTY_SUBSCRIPTIONS,
	notifications,
	onMarkAsRead,
	onMarkAllAsRead,
	onDelete,
	onToggleFavorite,
	onExpandedChange,
	layout,
	compactView = false,
	isFavoritesView = false,
}: NotificationListProps) {
	const isCollapsible = compactView || isAlwaysCollapsed(layout);
	const isAllView = !subscription && !isFavoritesView;
	const scrollContainerRef = useRef<HTMLDivElement>(null);
	const [deletingIds, setDeletingIds] = useState<Set<string>>(new Set());
	const [showIgnored, setShowIgnored] = useState(false);

	// Scroll to top when window is shown (tray icon click)
	useTauriEvent(events.windowShown, () => {
		scrollContainerRef.current?.scrollTo({ top: 0 });
	});

	const handleDelete = useCallback(
		(id: string) => {
			setDeletingIds((prev) => new Set(prev).add(id));
			// Wait for animation to finish, then actually delete
			setTimeout(() => {
				setDeletingIds((prev) => {
					const next = new Set(prev);
					next.delete(id);
					return next;
				});
				onDelete(id);
			}, 300);
		},
		[onDelete],
	);

	const handleExpandedChange = useCallback(
		(notificationId: string, expanded: boolean) => {
			// Persist expanded state to database
			notificationsApi.setExpanded(notificationId, expanded).catch((err) => {
				console.error("[Background] Failed to persist expand state:", err);
			});
			// Notify parent to update local state
			if (onExpandedChange) {
				onExpandedChange(notificationId, expanded);
			}
		},
		[onExpandedChange],
	);

	// Create lookup map for topic names
	const topicNames = useMemo(() => {
		const map = new Map<string, string>();
		for (const sub of subscriptions) {
			map.set(sub.id, sub.displayName || sub.topic);
		}
		return map;
	}, [subscriptions]);

	const unreadCount = useMemo(() => {
		let count = 0;
		for (const n of notifications) {
			if (!n.read && !n.ignored) count++;
		}
		return count;
	}, [notifications]);

	const hasIgnored = useMemo(
		() => notifications.some((n) => n.ignored),
		[notifications],
	);

	const visibleNotifications = useMemo(
		() =>
			showIgnored ? notifications : notifications.filter((n) => !n.ignored),
		[notifications, showIgnored],
	);

	const virtualizer = useVirtualizer({
		count: visibleNotifications.length,
		getScrollElement: () => scrollContainerRef.current,
		estimateSize: () => ESTIMATED_HEIGHT[layout],
		overscan: 5,
		getItemKey: (i) => visibleNotifications[i].id,
	});

	if (isAllView && subscriptions.length === 0) {
		return <EmptyState type="no-topic" />;
	}

	const showTopicName = isAllView || isFavoritesView;
	const headerTitle = isFavoritesView
		? "Favorites"
		: subscription
			? subscription.displayName || subscription.topic
			: "All Notifications";

	return (
		<div className="flex-1 flex flex-col min-h-0 overflow-hidden">
			<NotificationListHeader
				icon={getHeaderIcon(isFavoritesView, isAllView)}
				title={headerTitle}
				unreadCount={unreadCount}
				onMarkAllAsRead={onMarkAllAsRead}
				showIgnored={showIgnored}
				onShowIgnoredChange={setShowIgnored}
				hasIgnored={hasIgnored}
			/>

			{visibleNotifications.length === 0 ? (
				<EmptyState type="no-notifications" />
			) : (
				<div
					ref={scrollContainerRef}
					className="flex-1 overflow-y-auto min-h-0"
				>
					<div
						className={cn(
							BOXED_LAYOUTS.has(layout) ? "p-3" : "pb-3",
							layout === "chat" && "pt-1.5",
						)}
					>
						<div
							className="relative"
							style={{ height: virtualizer.getTotalSize() }}
						>
							{virtualizer.getVirtualItems().map((item) => {
								const notification = visibleNotifications[item.index];
								const previous = visibleNotifications[item.index - 1];
								return (
									<div
										key={item.key}
										data-index={item.index}
										ref={virtualizer.measureElement}
										className={cn(
											"absolute top-0 left-0 w-full",
											BOXED_LAYOUTS.has(layout) && "pb-1.5",
										)}
										style={{ transform: `translateY(${item.start}px)` }}
									>
										{layout === "logbook" &&
										(!previous ||
											!isSameDay(
												previous.timestamp,
												notification.timestamp,
											)) ? (
											<DayHeading timestamp={notification.timestamp} />
										) : null}
										{/* delete keyframes animate transform, so they can't share the positioned wrapper */}
										<div
											className={cn(
												deletingIds.has(notification.id) &&
													"notification-deleting",
												notification.ignored && "opacity-50",
											)}
										>
											<NotificationCard
												notification={notification}
												layout={layout}
												continuesTopic={
													previous?.topicId === notification.topicId
												}
												topicName={
													showTopicName
														? topicNames.get(notification.topicId)
														: undefined
												}
												onMarkAsRead={onMarkAsRead}
												onDelete={handleDelete}
												onToggleFavorite={onToggleFavorite}
												isCollapsible={isCollapsible}
												isExpanded={!isCollapsible || notification.isExpanded}
												onExpandedChange={handleExpandedChange}
											/>
										</div>
									</div>
								);
							})}
						</div>
					</div>
				</div>
			)}
		</div>
	);
});
