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
//% END

//% MAIN_ACTIVITY_ON_CREATE
        // The volume keys change the volume of the game even when it is silent.
        setVolumeControlStream(android.media.AudioManager.STREAM_MUSIC);
//% END
