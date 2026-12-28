//% MAIN_ACTIVITY_BODY
    // ASCII only in this file: javac in the build image refuses any other letter.
    // The engine takes every key. Volume goes back to the system: it handles the key
    // when the window answers "not mine".
    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        switch (event.getKeyCode()) {
            case KeyEvent.KEYCODE_VOLUME_UP:
            case KeyEvent.KEYCODE_VOLUME_DOWN:
            case KeyEvent.KEYCODE_VOLUME_MUTE:
                return false;
            // Back does not close the game: a child touches this key and gesture by chance.
            // The way out is in the settings for adults.
            case KeyEvent.KEYCODE_BACK:
                return true;
            default:
                return super.dispatchKeyEvent(event);
        }
    }

    // Since Android 11 the engine only draws under the bars of the system and leaves them on the
    // screen. While the bottom bar is seen, one swipe from the edge throws the child out of the
    // game. A hidden bar only shows itself for a moment. The system brings the bars back with
    // its own windows, so they are hidden every time the game is in front again.
    @Override
    public void onWindowFocusChanged(boolean inFront) {
        super.onWindowFocusChanged(inFront);
        if (inFront && Build.VERSION.SDK_INT >= 30) {
            android.view.WindowInsetsController bars = getWindow().getInsetsController();
            bars.setSystemBarsBehavior(
                    android.view.WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            bars.hide(WindowInsets.Type.systemBars());
        }
    }

    // Updates over the internet. The game calls these from its own thread.
    private final gorodok.update.Fetch updateFetch = new gorodok.update.Fetch();
    private final gorodok.update.Install updateInstall = new gorodok.update.Install(this);

    public void updateFetch(String address, String path, long limit, String sha256) {
        updateFetch.start(address, path, limit, sha256);
    }

    public long updateFetched() {
        return updateFetch.progress();
    }

    public void updateInstall(String path) {
        updateInstall.start(path);
    }

    public int updateInstalled() {
        return updateInstall.state();
    }

    public boolean updateFreeNetwork() {
        return updateInstall.freeNetwork();
    }
//% END

//% MAIN_ACTIVITY_ON_CREATE
        // The volume keys change the volume of the game even when it is silent.
        setVolumeControlStream(android.media.AudioManager.STREAM_MUSIC);
//% END
