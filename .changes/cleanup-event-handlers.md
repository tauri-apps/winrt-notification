---
tauri-winrt-notification: patch
---

Unregister `Activated`, `Dismissed`, and `Failed` event tokens once a toast reaches a terminal event or fails to show, fixing a Windows handle leak (~3 handles per toast).
