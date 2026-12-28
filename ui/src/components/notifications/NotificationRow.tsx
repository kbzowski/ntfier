import type { ReactNode } from "react";
import { PRIORITY_CONFIG } from "@/lib/constants";
import { cn } from "@/lib/utils";
import type { MessageLayout, Notification } from "@/types/ntfy";
import { NotificationActions } from "./NotificationActions";
import { NotificationAttachments } from "./NotificationAttachments";
import {
	ExpandChevron,
	MessageIcon,
	NotificationTools,
} from "./NotificationHeader";
import { PriorityIcon } from "./PriorityBadge";
import { ClockTime, RelativeTime } from "./RelativeTime";

interface NotificationRowProps {
	layout: Exclude<MessageLayout, "cards">;
	notification: Notification;
	/** Title with its emojis; empty when the publisher set none. */
	title: string;
	message: ReactNode;
	topicName?: string;
	continuesTopic: boolean;
	isCollapsible: boolean;
	isExpanded: boolean;
	onExpandedChange: (expanded: boolean) => void;
	onClick: () => void;
	onToggleFavorite?: (id: string) => void;
	onDelete?: (id: string) => void;
}

function UnreadDot({ read }: { read: boolean }) {
	return (
		<span className={cn("size-2 shrink-0 rounded-full", !read && "bg-primary")}>
			{read ? null : <span className="sr-only">Unread</span>}
		</span>
	);
}

function TitleLine({
	start,
	end,
	children,
}: {
	start: ReactNode;
	end: ReactNode;
	children: ReactNode;
}) {
	return (
		<div className="flex items-start gap-2">
			{start}
			<div className="min-w-0 flex-1 text-[15px] leading-[22px] break-words">
				{children}
			</div>
			<span className="-my-px flex shrink-0 items-center gap-1">{end}</span>
		</div>
	);
}

const TICKET_HEADER: Record<number, string> = {
	4: "bg-amber-500/10 dark:bg-amber-500/15",
	// White beats the icon's own priority color
	5: "border-red-700 bg-red-700 [&_*]:text-white! dark:border-red-800 dark:bg-red-800",
};

const UNREAD_NOTE: Record<number, string> = {
	4: "bg-amber-500/20",
	5: "bg-red-500/20",
};

/** One message in every layout except the original cards. */
export function NotificationRow({
	layout,
	notification,
	title,
	message,
	topicName,
	continuesTopic,
	isCollapsible,
	isExpanded,
	onExpandedChange,
	onClick,
	onToggleFavorite,
	onDelete,
}: NotificationRowProps) {
	const { id, read, priority, timestamp, isFavorite } = notification;
	const preview = notification.message.slice(0, 200);
	// A collapsed row without a title would be blank
	const heading = title || (isCollapsible && !isExpanded ? preview : "");

	// Lies over the row's first line instead of wrapping it: the line has buttons
	const trigger = isCollapsible && (
		<button
			type="button"
			aria-expanded={isExpanded}
			aria-label={title || preview || "Message details"}
			onClick={() => onExpandedChange(!isExpanded)}
			className="absolute inset-0 cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring"
		/>
	);

	const icon = notification.icon && <MessageIcon url={notification.icon} />;

	const tools = (
		<NotificationTools
			click={notification.click}
			isFavorite={isFavorite}
			onToggleFavorite={
				onToggleFavorite ? () => onToggleFavorite(id) : undefined
			}
			onDelete={onDelete ? () => onDelete(id) : undefined}
		/>
	);

	const chevron = isCollapsible && <ExpandChevron isExpanded={isExpanded} />;

	const lineEnd = (
		<>
			{tools}
			{chevron}
		</>
	);

	const body = message && (
		<div
			className={cn(
				"max-w-[72ch] text-sm break-words selectable",
				read && "text-muted-foreground",
				!read && !title && "font-semibold",
			)}
		>
			{message}
		</div>
	);

	const extras = (
		<>
			<div className="max-w-[72ch]">
				<NotificationAttachments attachments={notification.attachments} />
			</div>
			<NotificationActions
				notificationId={id}
				actions={notification.actions}
				plain
			/>
		</>
	);

	const labels = (
		layout === "chat" || layout === "tickets"
			? notification.tags
			: [topicName, ...notification.tags]
	)
		.filter(Boolean)
		.join(", ");
	const meta = labels && (
		<p className="mt-0.5 text-[13px] text-muted-foreground break-words">
			{labels}
		</p>
	);

	// Mouse shortcut only; collapsible rows are marked as read by their trigger
	const handleClick = isCollapsible ? undefined : onClick;

	if (layout === "inbox") {
		return (
			<article
				className={cn(
					"group border-b border-border transition-colors hover:bg-accent/50",
					isExpanded && "bg-accent/30",
				)}
			>
				<div className="relative flex h-10 items-center gap-3 px-6 text-sm">
					{trigger}
					<UnreadDot read={read} />
					{topicName && (
						<span
							className={cn(
								"hidden w-28 shrink-0 truncate sm:block",
								read ? "text-muted-foreground" : "font-semibold",
							)}
						>
							{topicName}
						</span>
					)}
					<span className="w-4 shrink-0">
						<PriorityIcon priority={priority} />
					</span>
					{icon}
					<span className="min-w-0 flex-1 truncate">
						{title && (
							<span className={cn("mr-2", !read && "font-semibold")}>
								{title}
							</span>
						)}
						{!isExpanded && (
							<span className="text-muted-foreground">{preview}</span>
						)}
					</span>
					<span
						className={cn(
							"shrink-0 items-center gap-1 group-hover:flex group-focus-within:flex",
							isFavorite || notification.click ? "flex" : "hidden",
						)}
					>
						{tools}
					</span>
					<RelativeTime
						timestamp={timestamp}
						className="shrink-0 text-xs text-muted-foreground tabular-nums"
					/>
				</div>
				{isExpanded && (
					<div
						className={cn(
							"pr-6 pb-3.5 pl-[72px]",
							// Lines up with the title, past the topic column
							topicName && "sm:pl-[196px]",
						)}
					>
						{body}
						{meta}
						{extras}
					</div>
				)}
			</article>
		);
	}

	if (layout === "tickets") {
		const time = (
			<RelativeTime
				timestamp={timestamp}
				className="text-xs whitespace-nowrap text-foreground/75"
			/>
		);
		return (
			// biome-ignore lint/a11y/useKeyWithClickEvents: mouse shortcut, same as the cards
			<article
				className={cn(
					"group overflow-hidden rounded-lg border border-border",
					priority === 5 && "border-red-700 dark:border-red-800",
				)}
				onClick={handleClick}
			>
				<div className="relative">
					{trigger}
					<div
						className={cn(
							"flex h-8 items-center gap-2 border-b border-border px-3 text-[13px]",
							TICKET_HEADER[priority] ?? "bg-muted/60",
						)}
					>
						<PriorityIcon priority={priority} />
						{topicName && (
							<span className="truncate font-semibold">{topicName}</span>
						)}
						{priority !== 3 && (
							<span
								aria-hidden="true"
								className={cn(
									"font-semibold",
									PRIORITY_CONFIG[priority].textClass,
								)}
							>
								{PRIORITY_CONFIG[priority].label}
							</span>
						)}
						{/* A single topic's header would be empty on the left */}
						{!topicName && time}
						<span className="ml-auto flex shrink-0 items-center gap-1.5">
							{tools}
							{topicName && time}
							{chevron}
						</span>
					</div>
					{(heading || icon) && (
						<div
							className={cn(
								"flex items-start gap-2 px-3 pt-2.5",
								!isExpanded && "pb-2.5",
							)}
						>
							{icon}
							<h3
								className={cn(
									"min-w-0 text-[15px] leading-[22px] break-words",
									read ? "font-normal" : "font-semibold",
								)}
							>
								{heading}
							</h3>
						</div>
					)}
				</div>
				{isExpanded && (
					<div className={cn("px-3 pb-3", !heading && !icon && "pt-2.5")}>
						{body}
						{meta}
						{extras}
					</div>
				)}
			</article>
		);
	}

	if (layout === "notes") {
		return (
			// biome-ignore lint/a11y/useKeyWithClickEvents: mouse shortcut, same as the cards
			<article
				className={cn(
					"group rounded-lg border px-3.5 py-3 transition-colors",
					read
						? "border-border hover:bg-accent/50"
						: [
								// Muted text is too faint on the fill
								"border-transparent [&_button]:decoration-current [&_.text-muted-foreground:not(button)]:text-foreground/75",
								UNREAD_NOTE[priority] ?? "bg-muted dark:bg-muted/50",
							],
				)}
				onClick={handleClick}
			>
				<div className="relative">
					{trigger}
					<TitleLine
						start={
							<>
								{priority !== 3 && (
									<span className="pt-[3px]">
										<PriorityIcon priority={priority} />
									</span>
								)}
								{icon}
							</>
						}
						end={
							<>
								{tools}
								<RelativeTime
									timestamp={timestamp}
									className="ml-1 text-xs leading-[22px] whitespace-nowrap text-muted-foreground"
								/>
								{chevron}
							</>
						}
					>
						<h3 className={read ? "font-normal" : "font-semibold"}>
							{heading}
						</h3>
					</TitleLine>
				</div>
				{isExpanded && (
					<>
						{body}
						{meta}
						{extras}
					</>
				)}
			</article>
		);
	}

	if (layout === "logbook") {
		const titleLine = (
			<TitleLine start={icon} end={lineEnd}>
				<h3 className={read ? "font-normal" : "font-semibold"}>{heading}</h3>
			</TitleLine>
		);
		return (
			// biome-ignore lint/a11y/useKeyWithClickEvents: mouse shortcut, same as the cards
			<article
				className={cn(
					"group relative flex gap-3 border-b border-border px-6 py-2.5 transition-colors hover:bg-accent/50",
					priority === 5 && !read && "bg-red-500/10 hover:bg-red-500/15",
				)}
				onClick={handleClick}
			>
				<ClockTime
					timestamp={timestamp}
					className="shrink-0 text-sm leading-[22px] whitespace-nowrap text-muted-foreground tabular-nums"
				/>
				<span className="w-4 shrink-0 pt-[3px]">
					<PriorityIcon priority={priority} />
				</span>
				<div className="min-w-0 flex-1">
					{isCollapsible ? (
						<>
							<div className="relative">
								{trigger}
								{titleLine}
								{meta}
							</div>
							{isExpanded && (
								<div className="mt-1">
									{body}
									{extras}
								</div>
							)}
						</>
					) : (
						<>
							{titleLine}
							{body}
							{meta}
							{extras}
						</>
					)}
				</div>
			</article>
		);
	}

	const showTopic = topicName && !continuesTopic;
	return (
		<div className={cn("flex gap-3 px-6", showTopic && "pt-4")}>
			{topicName && (
				<div className="w-8 shrink-0" aria-hidden="true">
					{showTopic && (
						<div className="grid size-8 place-items-center rounded-md border border-border bg-muted text-sm font-semibold uppercase">
							{[...topicName][0]}
						</div>
					)}
				</div>
			)}
			<div className="min-w-0 flex-1">
				{showTopic && (
					<h2 className="text-sm leading-5 font-semibold text-muted-foreground">
						{topicName}
					</h2>
				)}
				{/* biome-ignore lint/a11y/useKeyWithClickEvents: mouse shortcut, same as the cards */}
				<article
					className="group -mx-2 rounded-md px-2 py-1.5 transition-colors hover:bg-accent/50"
					onClick={handleClick}
				>
					<div className="relative">
						{trigger}
						<TitleLine
							start={
								<>
									{!read && (
										<span className="flex h-[22px] items-center">
											<UnreadDot read={read} />
										</span>
									)}
									{icon}
								</>
							}
							end={lineEnd}
						>
							<h3 className="inline font-semibold">{heading}</h3>
							{priority !== 3 && (
								<span
									className={cn(
										"ml-2 text-sm font-semibold",
										PRIORITY_CONFIG[priority].textClass,
									)}
								>
									{PRIORITY_CONFIG[priority].label}
								</span>
							)}
							<RelativeTime
								timestamp={timestamp}
								className="ml-2 text-xs whitespace-nowrap text-muted-foreground"
							/>
						</TitleLine>
					</div>
					{isExpanded && (
						<>
							{body}
							{meta}
							{extras}
						</>
					)}
				</article>
			</div>
		</div>
	);
}
