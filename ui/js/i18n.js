/* Maestro — строки интерфейса (RU / EN). Коротко и по-человечески. */
(function (root) {
	"use strict";
	var DICT = {
		ru: {
			noTrack: "Тишина",
			noTrackSub: "Запусти музыку в любом плеере",
			noAgents: "Сейчас тихо",
			noAgentsSub: "Сеансы Claude Code появятся здесь",
			noBoard: "Заданий нет",
			noBoardSub: "Добавь файл в папку заданий",
			noShelf: "Полка пуста",
			noShelfSub: "Перетащи файл или картинку сюда",
			waiting: "ждёт ответа",
			working: "работает",
			done: "готово",
			error: "ошибка",
			idle: "спокойно",
			prev: "Назад",
			next: "Вперёд",
			seekLabel: "Позиция трека",
			volumeLabel: "Громкость",
			muteLabel: "Без звука",
			micLabel: "Микрофон",
			batteryLabel: "Батарея",
			deviceLabel: "Устройство",
			allow: "Разрешить",
			always: "Всегда",
			deny: "Запретить",
			pass: "Открыть чат",
			send: "Отправить",
			back: "Назад",
			cancel: "Отмена",
			openFolder: "Папка",
			hideAgent: "Скрыть",
			copyLine: "Копировать",
			copied: "Скопировано",
			openReport: "Отчёт",
			openFile: "Открыть",
			remove: "Убрать",
			copyPath: "Путь",
			dragOut: "Вытащить",
			stopMode: "Стоп",
			cardDoing: "Сделать",
			cardNo: "Нет",
			lim5h: "5 ч",
			limWeek: "нед",
			doneIn: "готово за {t}",
			sModesOn: "Показывать режимы и задания",
			sModesOnSub: "Самоулучшение, ревизия и список заданий для агентов",
			otherAnswerPlaceholder: "Свой ответ…",
			questionStep: "Вопрос {i} из {n}",
			permWant: "Claude хочет",
			permDanger: "Опасно",
			permDefault: "выполнить действие",
			timerAdd: "Таймер: ещё 5 минут",
			timerDone: "Время вышло",
			allowedPrefix: "Разрешено:",
			waitShort: "ждёт",
			restart: "Перезапустить",
			kind_image: "картинка",
			kind_file: "файл",
			kind_folder: "папка",
			board_ready: "можно запускать",
			board_sent: "отправлено",
			board_review: "на проверке",
			board_accepted: "принято",
			deniedPrefix: "Запрещено:",
			limits5h: "Лимит на 5 часов",
			limitsWeek: "Лимит на неделю",
			settings: "Настройки",
			updateAvail: "Доступно обновление {v}",
			updateDownloading: "Загрузка {v} · {p}%",
			updateReady: "Готово к установке {v}",
			updateFailed: "Не удалось обновить",
			updateInstall: "Обновить",
			updateCheck: "Проверить",
			welcomeTitle: "Maestro готов",
			welcomeSub: "Наведи: музыка. Нажми: все чаты Claude",
			welcomeStart: "Понятно",
			dismiss: "Скрыть",
			minAgo: "{n} мин",
			secAgo: "{n} с",
			hourAgo: "{n} ч",
			justNow: "только что",
			sTitle: "Настройки Maestro",
			sGeneral: "Общее",
			sIsland: "Остров",
			sMusic: "Музыка",
			sClaude: "Claude Code",
			sModes: "Режимы",
			sKeys: "Клавиши",
			sAbout: "О программе",
			sLang: "Язык",
			sAutostart: "Запускать вместе с Windows",
			sReducedMotion: "Меньше движения",
			sSystem: "Как в системе",
			sOn: "Включено",
			sOff: "Выключено",
			sSkin: "Вид острова",
			sSkinBlack: "Чёрный",
			sSkinCover: "Цвет обложки",
			sScreen: "Экран",
			sScreenMain: "Основной",
			sScreenCursor: "Где курсор",
			sHideFullscreen: "Прятать в полноэкранных играх и видео",
			sQuietFrom: "Тихие часы с",
			sQuietTo: "по",
			sHud: "Показывать громкость и устройства",
			sShelf: "Включить полку для файлов",
			sSounds: "Тихие звуки отклика",
			sMusicToggle: "Показывать музыку",
			sAgentsToggle: "Показывать агентов",
			sClaudeStatus: "Подключение к Claude Code",
			sClaudeConnected: "Подключено",
			sClaudeDisconnected: "Не подключено",
			sClaudePreview: "Что добавится в настройки Claude Code",
			sClaudeConnect: "Подключить",
			sClaudeDisconnect: "Отключить",
			sModesDir: "Папка режимов",
			sBoardDir: "Папка заданий",
			sHotkeyToggle: "Открыть и закрыть остров",
			sHotkeyAllow: "Разрешить запрос",
			sHotkeyDeny: "Запретить запрос",
			sPressKey: "Нажми сочетание…",
			sVersion: "Версия",
			sLicense: "Локально, без телеметрии и отправки данных",
			sQuit: "Выйти из Maestro",
			sSaved: "Сохранено",
			tab_home: "Чаты",
			tab_modes: "Режимы",
			tab_board: "Задания",
			tab_shelf: "Полка",
			playPause: "Играть или пауза",
			timerStop: "Сбросить таймер",
			workingN: "{n} в работе",
			resetsIn: "обновится через {t}",
			modeLive: "Работает сейчас",
			modeEdits: "Делает сам",
			modeReads: "Только смотрит",
			runFailed: "Не получилось",
			runStopped: "Остановлено до конца",
			runNoVerdict: "Закончил, подробности в отчёте",
			run_done: "готово",
			run_failed: "не вышло",
			run_stopped: "остановлено",
			checked: "Проверка:",
			left: "Осталось:",
			openChat: "Открыть чат",
			newFile: "новый",
			chatLater: "Чат откроется, когда закончит",
			noChangesYet: "Пока ничего не изменил",
			filesTitle: "Изменённые файлы",
			history: "Прошлые итоги",
			undone: "Правки возвращены назад",
			noChanges: "Файлы не менялись",
			undo: "Вернуть как было",
			undoSure: "Точно вернуть?",
			nextTitle: "Что дальше",
			pickFolder: "Какой проект смотреть?",
			modesHint: "Выбери режим сверху",
			modesHintSub: "Он сделает работу сам, покажет итог и оставит чат в Claude Code",
			filesChanged: "Изменено файлов: {n}",
			sOpenChat: "Открывать чат, когда режим закончил",
			sOpenChatSub: "Появится в Claude Code, как только ты на пару секунд остановишься",
			details: "Подробнее",
			resultReady: "Итог готов",
			permRun: "Claude хочет выполнить команду",
			today: "сегодня",
			yesterday: "вчера",
		},
		en: {
			noTrack: "Silence",
			noTrackSub: "Play music in any player",
			noAgents: "No agents",
			noAgentsSub: "Claude Code sessions appear here",
			noBoard: "No tasks",
			noBoardSub: "Add a file to the tasks folder",
			noShelf: "Shelf is empty",
			noShelfSub: "Drop a file or image here",
			waiting: "waiting",
			working: "working",
			done: "done",
			error: "error",
			idle: "idle",
			prev: "Previous",
			next: "Next",
			seekLabel: "Track position",
			volumeLabel: "Volume",
			muteLabel: "Muted",
			micLabel: "Microphone",
			batteryLabel: "Battery",
			deviceLabel: "Device",
			allow: "Allow",
			always: "Always",
			deny: "Deny",
			pass: "Open chat",
			send: "Send",
			back: "Back",
			cancel: "Cancel",
			openFolder: "Folder",
			hideAgent: "Hide",
			copyLine: "Copy",
			copied: "Copied",
			openReport: "Report",
			openFile: "Open",
			remove: "Remove",
			copyPath: "Path",
			dragOut: "Drag out",
			stopMode: "Stop",
			cardDoing: "Do it",
			cardNo: "No",
			lim5h: "5h",
			limWeek: "week",
			doneIn: "done in {t}",
			sModesOn: "Show modes and tasks",
			sModesOnSub: "Self-improvement, review and the task list for agents",
			otherAnswerPlaceholder: "Your answer…",
			questionStep: "Question {i} of {n}",
			permWant: "Claude wants to",
			permDanger: "Dangerous",
			permDefault: "run action",
			timerAdd: "Timer: 5 more minutes",
			timerDone: "Time is up",
			allowedPrefix: "Allowed:",
			waitShort: "waiting",
			restart: "Restart",
			kind_image: "image",
			kind_file: "file",
			kind_folder: "folder",
			board_ready: "ready to run",
			board_sent: "sent",
			board_review: "in review",
			board_accepted: "accepted",
			deniedPrefix: "Denied:",
			limits5h: "5-hour limit",
			limitsWeek: "Weekly limit",
			settings: "Settings",
			updateAvail: "Update available {v}",
			updateDownloading: "Downloading {v} · {p}%",
			updateReady: "Ready to install {v}",
			updateFailed: "Update failed",
			updateInstall: "Install",
			updateCheck: "Check",
			welcomeTitle: "Maestro is ready",
			welcomeSub: "Hover for player, click for agents and modes",
			welcomeStart: "Got it",
			dismiss: "Dismiss",
			minAgo: "{n}m",
			secAgo: "{n}s",
			hourAgo: "{n}h",
			justNow: "now",
			sTitle: "Maestro Settings",
			sGeneral: "General",
			sIsland: "Island",
			sMusic: "Music",
			sClaude: "Claude Code",
			sModes: "Modes",
			sKeys: "Shortcuts",
			sAbout: "About",
			sLang: "Language",
			sAutostart: "Launch with Windows",
			sReducedMotion: "Reduced motion",
			sSystem: "System",
			sOn: "On",
			sOff: "Off",
			sSkin: "Island skin",
			sSkinBlack: "Black",
			sSkinCover: "Cover color",
			sScreen: "Display",
			sScreenMain: "Primary",
			sScreenCursor: "Follow cursor",
			sHideFullscreen: "Hide in fullscreen games and video",
			sQuietFrom: "Quiet hours from",
			sQuietTo: "to",
			sHud: "Show volume and devices",
			sShelf: "Enable file shelf",
			sSounds: "Subtle feedback sounds",
			sMusicToggle: "Show music",
			sAgentsToggle: "Show agents",
			sClaudeStatus: "Claude Code connection",
			sClaudeConnected: "Connected",
			sClaudeDisconnected: "Not connected",
			sClaudePreview: "What will be added to Claude Code settings",
			sClaudeConnect: "Connect",
			sClaudeDisconnect: "Disconnect",
			sModesDir: "Modes folder",
			sBoardDir: "Tasks folder",
			sHotkeyToggle: "Toggle island",
			sHotkeyAllow: "Allow request",
			sHotkeyDeny: "Deny request",
			sPressKey: "Press shortcut…",
			sVersion: "Version",
			sLicense: "Local only, no telemetry or data sent",
			sQuit: "Quit Maestro",
			sSaved: "Saved",
			tab_home: "Chats",
			tab_modes: "Modes",
			tab_board: "Tasks",
			tab_shelf: "Shelf",
			playPause: "Play or pause",
			timerStop: "Reset timer",
			workingN: "{n} working",
			resetsIn: "resets in {t}",
			modeLive: "Working now",
			modeEdits: "Does the work",
			modeReads: "Only looks",
			runFailed: "It did not work",
			runStopped: "Stopped early",
			runNoVerdict: "Finished, details are in the report",
			run_done: "done",
			run_failed: "failed",
			run_stopped: "stopped",
			checked: "Checked:",
			left: "Left:",
			openChat: "Open chat",
			newFile: "new",
			chatLater: "The chat opens when it is done",
			noChangesYet: "Nothing changed yet",
			filesTitle: "Changed files",
			history: "Past results",
			undone: "Changes were undone",
			noChanges: "No files changed",
			undo: "Undo changes",
			undoSure: "Really undo?",
			nextTitle: "What next",
			pickFolder: "Which project?",
			modesHint: "Pick a mode above",
			modesHintSub: "It does the work, shows the result and leaves a chat in Claude Code",
			filesChanged: "Files changed: {n}",
			sOpenChat: "Open the chat when a mode is done",
			sOpenChatSub: "It appears in Claude Code as soon as you pause for a couple of seconds",
			details: "Details",
			resultReady: "Result ready",
			permRun: "Claude wants to run a command",
			today: "today",
			yesterday: "yesterday",
		},
	};
	function getLang(lang) {
		return lang === "en" ? "en" : "ru";
	}
	function t(lang, key, vars) {
		var table = DICT[getLang(lang)];
		var s = (table && table[key]) || DICT.ru[key] || key;
		if (!vars) return s;
		return s.replace(/\{(\w+)\}/g, function (_, k) {
			return vars[k] !== undefined ? String(vars[k]) : "";
		});
	}
	function fmtTime(sec) {
		sec = Math.max(0, Math.round(Number(sec) || 0));
		var m = Math.floor(sec / 60);
		var s = sec % 60;
		return m + ":" + (s < 10 ? "0" : "") + s;
	}
	function fmtAgo(lang, sinceMs, nowMs) {
		if (!sinceMs) return "";
		var diff = Math.max(0, Math.floor(((nowMs || Date.now()) - sinceMs) / 1000));
		if (diff < 20) return t(lang, "justNow");
		if (diff < 60) return t(lang, "secAgo", { n: diff });
		if (diff < 3600) return t(lang, "minAgo", { n: Math.floor(diff / 60) });
		return t(lang, "hourAgo", { n: Math.floor(diff / 3600) });
	}
	/** «сегодня 14:05», «вчера», «12 дек.» */
	function fmtDay(lang, ms, nowMs) {
		if (!ms) return "";
		var d = new Date(ms), now = new Date(nowMs || Date.now()), loc = getLang(lang) === "ru" ? "ru-RU" : "en-GB";
		var days = Math.round((new Date(now.getFullYear(), now.getMonth(), now.getDate()) - new Date(d.getFullYear(), d.getMonth(), d.getDate())) / 86400000);
		if (days === 0) return t(lang, "today") + " " + d.toLocaleTimeString(loc, { hour: "2-digit", minute: "2-digit" });
		return days === 1 ? t(lang, "yesterday") : d.toLocaleDateString(loc, { day: "numeric", month: "short" });
	}
	/** Сколько осталось: «2 ч», «4 дн». */
	function fmtLeft(lang, ms, nowMs) {
		var min = Math.max(1, Math.round((ms - (nowMs || Date.now())) / 60000)), ru = getLang(lang) === "ru";
		if (min < 60) return min + (ru ? " мин" : " min");
		if (min < 2880) return Math.round(min / 60) + (ru ? " ч" : " h");
		return Math.round(min / 1440) + (ru ? " дн" : " days");
	}
	function humanPermission(lang, ask) {
		var l = getLang(lang);
		var tool = String((ask && ask.tool) || "");
		var text = String((ask && ask.text) || "").trim();
		var detail = String((ask && ask.detail) || "").trim();
		var lower = text.toLowerCase();
		var rmMatch = !/[;&|]/.test(text) && text.match(/^\s*(?:rm\s+-rf?|del|remove-item|rmdir)\s+(["']?)([^"']+)\1/i);
		if (rmMatch && rmMatch[2]) {
			var target = rmMatch[2].trim();
			return {
				headline: l === "ru" ? "Claude хочет удалить " + target : "Claude wants to delete " + target,
				sub: text + (detail ? " · " + detail : ""),
			};
		}
		if (/^(write|edit|multiedit|notebookedit)/i.test(tool)) {
			var shortFile = text.split(/[\\/]/).pop() || text;
			return {
				headline: l === "ru" ? "Claude хочет изменить " + shortFile : "Claude wants to edit " + shortFile,
				sub: detail || text,
			};
		}
		if (/^read$/i.test(tool)) {
			var rf = text.split(/[\\/]/).pop() || text;
			return {
				headline: l === "ru" ? "Claude хочет прочитать " + rf : "Claude wants to read " + rf,
				sub: detail || text,
			};
		}
		if (/^web/i.test(tool) || lower.indexOf("curl ") === 0 || lower.indexOf("http") === 0) {
			return {
				headline: l === "ru" ? "Claude хочет открыть сеть" : "Claude wants network access",
				sub: text || detail,
			};
		}
		if (/^bash|shell|exec/i.test(tool) || text) {
			return {
				headline: l === "ru" ? "Claude хочет выполнить " + (text || tool) : "Claude wants to run " + (text || tool),
				sub: detail,
			};
		}
		return {
			headline: t(l, "permWant") + " " + t(l, "permDefault"),
			sub: detail || text,
		};
	}
	function fmtSize(bytes, lang) {
		var u = lang === "ru" ? [" Б", " КБ", " МБ"] : [" B", " KB", " MB"];
		bytes = Number(bytes) || 0;
		if (bytes <= 0) return "";
		if (bytes < 1024) return bytes + u[0];
		if (bytes < 1024 * 1024) return (bytes / 1024).toFixed(0) + u[1];
		return (bytes / (1024 * 1024)).toFixed(1) + u[2];
	}
	var api = { t: t, getLang: getLang, fmtTime: fmtTime, fmtAgo: fmtAgo, fmtDay: fmtDay, fmtLeft: fmtLeft, humanPermission: humanPermission, fmtSize: fmtSize };
	if (typeof module !== "undefined" && module.exports) module.exports = api;
	root.MaestroI18n = api;
})(typeof window !== "undefined" ? window : globalThis);
