/* Maestro — счёт дня: сколько ответов закончили чаты, когда и в каких проектах.
	 Лежит только на этом компьютере. Слов человека и модели здесь нет: время, длительность, проект. */
(function (root) {
	"use strict";
	const KEEP = 31, LOG = 600;
	const key = (d) => [d.getFullYear(), d.getMonth() + 1, d.getDate()].map((n) => String(n).padStart(2, "0")).join("-");
	const read = (name, empty) => { try { return JSON.parse(localStorage[name] || "") || empty; } catch (e) { return empty; } };
	const days = () => read("maestroDays", {});
	const log = () => read("maestroLog", []);
	/** Чат закончил ответ. */
	function add(took, id, project) {
		const all = days(), now = new Date(), day = all[key(now)] || [0, 0], ms = Math.min(took || 0, 6 * 3600000);
		all[key(now)] = [day[0] + 1, day[1] + ms];
		Object.keys(all).sort().slice(0, -KEEP).forEach((k) => delete all[k]);
		localStorage.maestroDays = JSON.stringify(all);
		localStorage.maestroLog = JSON.stringify(log().concat([[Date.now(), ms, id, project || ""]]).slice(-LOG));
	}
	const today = () => days()[key(new Date())] || [0, 0];
	/** Семь последних дней: [дата, [ответов, мс]]. */
	const week = () => { const all = days(); return [6, 5, 4, 3, 2, 1, 0].map((n) => { const d = new Date(); d.setDate(d.getDate() - n); return [d, all[key(d)] || [0, 0]]; }); };
	/** Сегодняшние ответы, новые сверху: {at, took, id, project}. */
	const list = () => { const k = key(new Date()); return log().filter((x) => key(new Date(x[0])) === k).map(([at, took, id, project]) => ({ at, took, id, project })).reverse(); };
	/** Минуты работы по часам суток: ответ раскладывается на все часы, в которые он шёл. */
	function hours() {
		const out = new Array(24).fill(0), start = new Date(); start.setHours(0, 0, 0, 0);
		list().forEach((x) => { for (let h = 0; h < 24; h++) { const a = start.getTime() + h * 3600000; out[h] += Math.max(0, Math.min(x.at, a + 3600000) - Math.max(x.at - x.took, a)) / 60000; } });
		return out;
	}
	/** Проекты дня по времени: [имя, мс, ответов]. */
	function projects() {
		const by = new Map();
		list().forEach((x) => { const p = by.get(x.project) || [x.project, 0, 0]; p[1] += x.took; p[2]++; by.set(x.project, p); });
		return [...by.values()].filter((p) => p[0]).sort((a, b) => b[1] - a[1] || b[2] - a[2]);
	}
	root.MaestroStats = { add, today, week, list, hours, projects, key };
})(typeof window !== "undefined" ? window : globalThis);
