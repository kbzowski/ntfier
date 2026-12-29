import { createFileRoute } from "@tanstack/react-router";
import { useCallback, useEffect, useState } from "react";
import { useTheme } from "@/components/common/ThemeProvider";
import { SettingsContent } from "@/components/dialogs/SettingsContent";
import { mockSubscriptions } from "@/data/mock-data";
import { useSettings } from "@/hooks/useSettings";
import { useTauriEvent } from "@/hooks/useTauriEvent";
import { validateSettingsSearch } from "@/lib/settingsSearch";
import { isTauri, subscriptionsApi, updateApi } from "@/lib/tauri";
import { events } from "@/types/bindings";
import type { Subscription } from "@/types/ntfy";

export const Route = createFileRoute("/settings")({
	head: () => ({ meta: [{ title: "Ntfier – Settings" }] }),
	validateSearch: validateSettingsSearch,
	component: SettingsWindow,
});

function SettingsWindow() {
	const { themeId, setThemeId, isSystemMode, setSystemMode, availableThemes } =
		useTheme();
	const { editServer, showUpdate: showUpdateParam } = Route.useSearch();
	const [edit, setEdit] = useState(editServer ? { url: editServer } : null);
	useTauriEvent(events.settingsEditServer, (payload) => {
		const { editServer: url } = validateSettingsSearch({ editServer: payload });
		if (url) setEdit({ url });
	});
	const [showUpdate, setShowUpdate] = useState(showUpdateParam ? {} : null);
	useTauriEvent(events.settingsShowUpdate, () => setShowUpdate({}));

	// Read-only, for the subscription count in the server removal confirmation
	const [subscriptions, setSubscriptions] = useState<Subscription[]>([]);
	const refreshSubscriptions = useCallback(async () => {
		if (!isTauri()) {
			setSubscriptions(mockSubscriptions);
			return;
		}
		try {
			setSubscriptions(await subscriptionsApi.getAll());
		} catch (err) {
			console.error("Failed to load subscriptions:", err);
		}
	}, []);
	useEffect(() => {
		refreshSubscriptions();
	}, [refreshSubscriptions]);
	useTauriEvent(events.subscriptionsSynced, refreshSubscriptions);

	const s = useSettings({
		onIgnoreRulesChanged: refreshSubscriptions,
		onServerRemoved: refreshSubscriptions,
	});
	const { settings, setUpdateInfo } = s;

	// The startup check ran before this window existed, so read its stored result
	useEffect(() => {
		if (!isTauri()) return;
		updateApi
			.getLastCheck()
			.then(setUpdateInfo)
			.catch((err) => console.error("Failed to load update result:", err));
	}, [setUpdateInfo]);

	return (
		<div className="flex h-screen flex-col p-4">
			<SettingsContent
				editServer={edit}
				showUpdate={showUpdate}
				themeId={themeId}
				onThemeChange={setThemeId}
				isSystemMode={isSystemMode}
				onSystemModeChange={setSystemMode}
				availableThemes={availableThemes}
				servers={settings.servers}
				onAddServer={s.addServer}
				onUpdateServer={s.updateServer}
				onRemoveServer={s.removeServer}
				onSyncServer={s.syncServer}
				onSetDefaultServer={s.setDefaultServer}
				autostart={s.autostart}
				onAutostartChange={s.setAutostart}
				minimizeToTray={settings.minimizeToTray ?? true}
				onMinimizeToTrayChange={s.setMinimizeToTray}
				startMinimized={settings.startMinimized ?? false}
				onStartMinimizedChange={s.setStartMinimized}
				updateInfo={s.updateInfo}
				onUpdateInfoChange={s.setUpdateInfo}
				notificationMethod={settings.notificationMethod ?? "native"}
				onNotificationMethodChange={s.setNotificationMethod}
				notificationForceDisplay={settings.notificationForceDisplay ?? false}
				onNotificationForceDisplayChange={s.setNotificationForceDisplay}
				notificationShowActions={settings.notificationShowActions ?? true}
				onNotificationShowActionsChange={s.setNotificationShowActions}
				notificationShowImages={settings.notificationShowImages ?? true}
				onNotificationShowImagesChange={s.setNotificationShowImages}
				notificationSound={settings.notificationSound ?? true}
				onNotificationSoundChange={s.setNotificationSound}
				connectionAlert={settings.connectionAlert ?? false}
				onConnectionAlertChange={s.setConnectionAlert}
				messageLayout={settings.messageLayout}
				onMessageLayoutChange={s.setMessageLayout}
				compactView={settings.compactView ?? false}
				onCompactViewChange={s.setCompactView}
				expandNewMessages={settings.expandNewMessages ?? true}
				onExpandNewMessagesChange={s.setExpandNewMessages}
				deleteLocalOnly={settings.deleteLocalOnly ?? true}
				onDeleteLocalOnlyChange={s.setDeleteLocalOnly}
				syncRead={settings.syncRead ?? false}
				onSyncReadChange={s.setSyncRead}
				retentionMaxAgeDays={settings.retentionMaxAgeDays ?? null}
				onRetentionMaxAgeDaysChange={s.setRetentionMaxAgeDays}
				retentionMaxPerSubscription={
					settings.retentionMaxPerSubscription ?? null
				}
				onRetentionMaxPerSubscriptionChange={s.setRetentionMaxPerSubscription}
				favoritesEnabled={settings.favoritesEnabled ?? false}
				onFavoritesEnabledChange={s.setFavoritesEnabled}
				subscriptions={subscriptions}
				ignoreRules={s.ignoreRules}
				onAddIgnoreRule={s.addIgnoreRule}
				onDeleteIgnoreRule={s.deleteIgnoreRule}
			/>
		</div>
	);
}
