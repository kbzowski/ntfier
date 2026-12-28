import { open } from "@tauri-apps/plugin-shell";
import { toast } from "sonner";
import { attachmentsApi, isTauri } from "@/lib/tauri";

/**
 * Downloads an attachment: in the browser, or by the backend when the server needs custom
 * headers, which a browser can't send.
 */
export async function downloadAttachment(url: string, name: string) {
	if (!isTauri()) {
		window.open(url, "_blank", "noopener,noreferrer");
		return;
	}
	const path = await attachmentsApi.download(url, name);
	if (path) toast.success("Attachment saved", { description: path });
	else await open(url);
}
