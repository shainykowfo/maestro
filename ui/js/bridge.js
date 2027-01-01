/* Maestro — единственный мост между интерфейсом и программой (Tauri или mock.js). */
(function (root) {
	"use strict";
	var tauriCore = root.__TAURI__ && root.__TAURI__.core;
	var tauriEvent = root.__TAURI__ && root.__TAURI__.event;
	var isTauri = !!(tauriCore && typeof tauriCore.invoke === "function");
	if (isTauri && root.document && root.document.documentElement) {
		root.document.documentElement.classList.add("in-tauri");
	}
	var listeners = [];
	var history = [];
	function emit(ev) {
		if (!ev || !ev.type) return;
		for (var i = 0; i < listeners.length; i++) {
			try { listeners[i](ev); } catch (e) { console.error("listener error", e); }
		}
	}
	if (isTauri && tauriEvent && typeof tauriEvent.listen === "function") {
		tauriEvent.listen("maestro", function (e) {
			if (e && e.payload) emit(e.payload);
		}).catch(function (err) { console.error("listen failed", err); });
		// файлы принимает остров, остальные окна их не считают второй раз
		if (!root.document.getElementById("island")) tauriEvent = null;
		if (tauriEvent) tauriEvent.listen("tauri://drag-drop", function (e) {
			emit({ type: "drag", on: false });
			if (e.payload && e.payload.paths) invoke("shelf.add", { paths: e.payload.paths });
		}).catch(function () {});
		if (tauriEvent) tauriEvent.listen("tauri://drag-enter", function (e) {
			if (e.payload && e.payload.paths && e.payload.paths.length) emit({ type: "drag", on: true });
		}).catch(function () {});
		if (tauriEvent) tauriEvent.listen("tauri://drag-leave", function () { emit({ type: "drag", on: false }); }).catch(function () {});
	} else if (root.MaestroMock && typeof root.MaestroMock.onEvent === "function") {
		root.MaestroMock.onEvent(emit);
	}
	function invoke(name, args) {
		args = args || {};
		history.push({ name: name, args: args, at: Date.now() });
		if (history.length > 300) history.shift();
		if (isTauri) {
			return tauriCore.invoke("cmd", { name: name, args: args }).catch(function (err) {
				return { ok: false, error: String(err || "error") };
			});
		}
		if (root.MaestroMock && typeof root.MaestroMock.handle === "function") {
			return Promise.resolve(root.MaestroMock.handle(name, args));
		}
		return Promise.resolve({ ok: true });
	}
	function onEvent(fn) {
		if (typeof fn === "function") listeners.push(fn);
		return function () {
			var idx = listeners.indexOf(fn);
			if (idx >= 0) listeners.splice(idx, 1);
		};
	}
	root.MaestroBridge = {
		isTauri: isTauri,
		invoke: invoke,
		onEvent: onEvent,
		getHistory: function () { return history; },
		clearHistory: function () { history.length = 0; },
		emitMock: emit,
	};
})(typeof window !== "undefined" ? window : globalThis);

// The browser menu with "Reload" does not belong in a program; text fields keep theirs.
document.addEventListener("contextmenu", (e) => { if (!e.target.closest("input, textarea")) e.preventDefault(); });
