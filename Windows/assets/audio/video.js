// Read-only discovery (0) and explicit clicks on the Canvas title bar. Choose the
// largest on-screen video. Never forward clicks to a site, probe an iframe,
// change playback in a background document, or rewrite player styles.
(command => {
    try {
        if (document.hidden || window !== window.top) return -1;
        let player = null, largest = 0;
        for (const v of document.querySelectorAll('video')) {
            const r = v.getBoundingClientRect();
            const w = Math.min(r.right,innerWidth) - Math.max(r.left,0);
            const h = Math.min(r.bottom,innerHeight) - Math.max(r.top,0);
            if (w < 48 || h < 28 || w*h <= largest) continue;
            const style = getComputedStyle(v);
            if (style.visibility !== 'visible' || Number(style.opacity) === 0) continue;
            if (v.checkVisibility && !v.checkVisibility({opacityProperty:true,visibilityProperty:true})) continue;
            largest = w*h;
            player = v;
        }
        if (command === 0) return !!player;
        if (!player) return -1;
        if (command === 1) {
            if (!player.paused) {
                player.pause();
                return player.paused ? 101 : -2;
            }
            const attempt = player.play();
            if (attempt) attempt.catch(() => {});
            return player.paused ? -2 : 102;
        }
        if (command === 2) {
            player.muted = !player.muted;
        } else if (command === 3 || command === 4) {
            const current = Math.round(player.volume * 100);
            const next = Math.max(0,Math.min(100,current+(command === 3 ? -10 : 10)));
            player.volume = next / 100;
            // Only the dedicated mute button can unmute an already muted site.
        } else {
            return -2;
        }
        return Math.round(player.volume * 100) + (player.muted ? 200 : 0);
    } catch { return -2; }
})(__SABLE_VIDEO_ACTION__)
