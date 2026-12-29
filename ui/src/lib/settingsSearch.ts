export interface SettingsSearch {
	editServer?: string;
	showUpdate?: true;
}

export function validateSettingsSearch(
	search: Record<string, unknown>,
): SettingsSearch {
	const { editServer, showUpdate } = search;
	if (showUpdate === true) return { showUpdate };
	if (typeof editServer !== "string" || !URL.canParse(editServer)) return {};
	return { editServer };
}
