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
