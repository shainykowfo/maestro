/* Maestro — единая система пружин. rAF крутится только пока идёт движение.
	 Поддерживает прерывание с сохранением скорости и настройку reducedMotion (system|on|off). */
(function (root) {
	"use strict";
	function raf(cb) {
		if (typeof requestAnimationFrame === "function") return requestAnimationFrame(cb);
		return setTimeout(function () { cb(Date.now()); }, 16);
	}
	function caf(id) {
		if (typeof cancelAnimationFrame === "function") cancelAnimationFrame(id);
		else clearTimeout(id);
	}
	function systemReduced() {
		try {
			return typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
		} catch (e) {
			return false;
		}
	}
	var motionMode = "system"; // "system" | "on" | "off"
	var activeFrames = 0;
	function setReducedMode(mode) {
		motionMode = mode === "on" || mode === "off" ? mode : "system";
	}
	function isReduced() {
		if (motionMode === "on") return true;
		if (motionMode === "off") return false;
		return systemReduced();
	}
	var EASE_MS = 160;
	var MAX_DT = 0.05;
	var MAX_SUB = 1 / 120;
	function Spring(opts) {
		opts = opts || {};
		this.value = typeof opts.from === "number" ? opts.from : 0;
		this.target = this.value;
		this.velocity = 0;
		this._k = typeof opts.stiffness === "number" ? opts.stiffness : 340;
		this._c = typeof opts.damping === "number" ? opts.damping : 27.6;
		this._m = typeof opts.mass === "number" ? opts.mass : 1;
		this._onUpdate = typeof opts.onUpdate === "function" ? opts.onUpdate : null;
		this._onRest = typeof opts.onRest === "function" ? opts.onRest : null;
		this._id = 0;
		this._running = false;
		this._last = -1;
		this._easeFrom = 0;
		this._easeT0 = -1;
		this._frame = this._frame.bind(this);
	}
	Spring.prototype._emit = function () {
		if (this._onUpdate) this._onUpdate(this.value);
	};
	Spring.prototype._isReduced = function () {
		return isReduced();
	};
	Spring.prototype._cancel = function () {
		if (this._id) {
			caf(this._id);
			this._id = 0;
			activeFrames = Math.max(0, activeFrames - 1);
		}
	};
	Spring.prototype._schedule = function () {
		if (!this._id) {
			activeFrames++;
			this._id = raf(this._frame);
		}
	};
	Spring.prototype.to = function (target) {
		if (Math.abs(target - this.target) < 0.001 && !this._running && Math.abs(this.value - target) < 0.02) {
			this.value = target;
			this.target = target;
			return;
		}
		this.target = target;
		if (this._isReduced()) {
			this._cancel();
			this._running = true;
			this._easeFrom = this.value;
			this._easeT0 = -1;
			this.velocity = 0;
			this._schedule();
			return;
		}
		if (!this._running) {
			this._running = true;
			this._last = -1;
			this._schedule();
		}
	};
	Spring.prototype.jumpTo = function (value) {
		this._cancel();
		this._running = false;
		this.value = value;
		this.target = value;
		this.velocity = 0;
		this._emit();
	};
	Spring.prototype.stop = function () {
		this._cancel();
		this._running = false;
		this.velocity = 0;
	};
	Spring.prototype.isRunning = function () {
		return this._running;
	};
	Spring.prototype._frame = function (t) {
		if (this._id) {
			this._id = 0;
			activeFrames = Math.max(0, activeFrames - 1);
		}
		if (!this._running) return;
		if (this._isReduced()) {
			if (this._easeT0 < 0) this._easeT0 = t;
			var k = Math.min(1, (t - this._easeT0) / EASE_MS);
			var s = k * k * (3 - 2 * k);
			this.value = this._easeFrom + (this.target - this._easeFrom) * s;
			if (k >= 1) {
				this.value = this.target;
				this._running = false;
				this._emit();
				if (this._onRest) this._onRest();
				return;
			}
			this._emit();
			this._schedule();
			return;
		}
		if (this._last < 0) {
			this._last = t;
			this._emit();
			this._schedule();
			return;
		}
		var dt = (t - this._last) / 1000;
		this._last = t;
		if (!(dt > 0)) dt = 1 / 120;
		if (dt > MAX_DT) dt = MAX_DT;
		var n = Math.max(1, Math.ceil(dt / MAX_SUB));
		var h = dt / n;
		var kk = this._k, c = this._c, m = this._m, tg = this.target;
		var x = this.value, v = this.velocity;
		for (var i = 0; i < n; i++) {
			var a = (-kk * (x - tg) - c * v) / m;
			v += a * h;
			x += v * h;
		}
		this.value = x;
		this.velocity = v;
		if (Math.abs(x - tg) < 0.05 && Math.abs(v) < 0.8) {
			this.value = tg;
			this.velocity = 0;
			this._running = false;
			this._emit();
			if (this._onRest) this._onRest();
			return;
		}
		this._emit();
		this._schedule();
	};
	root.MaestroMotion = {
		Spring: Spring,
		setReducedMode: setReducedMode,
		isReduced: isReduced,
		activeCount: function () { return activeFrames; },
	};
})(typeof window !== "undefined" ? window : globalThis);
