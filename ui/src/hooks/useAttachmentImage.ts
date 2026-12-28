import { useCallback, useEffect, useRef, useState } from "react";
import { attachmentsApi, isTauri } from "@/lib/tauri";

/**
 * Image source for an attachment. The webview can't send a server's custom headers, so
 * when it fails to load the image, the backend is asked for it once.
 *
 * @param onFailed - called when the backend can't load it either
 */
export function useAttachmentImage(url: string, onFailed?: () => void) {
	const [loaded, setLoaded] = useState<{ url: string; src: string } | null>(
		null,
	);
	const requested = useRef<string | null>(null);
	const latest = useRef({ url, onFailed });
	useEffect(() => {
		latest.current = { url, onFailed };
	}, [url, onFailed]);

	const onError = useCallback(() => {
		if (!isTauri() || requested.current === url) {
			latest.current.onFailed?.();
			return;
		}
		requested.current = url;
		attachmentsApi
			.loadImage(url)
			.then((src) => setLoaded({ url, src }))
			.catch((err) => {
				console.error("Failed to load attachment image:", err);
				if (latest.current.url === url) latest.current.onFailed?.();
			});
	}, [url]);

	return { src: loaded?.url === url ? loaded.src : url, onError };
}
