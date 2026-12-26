//% MAIN_ACTIVITY_BODY
    // Движок забирает себе все кнопки. Громкость отдаём системе: она обработает нажатие,
    // если окно ответило «не моё».
    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        switch (event.getKeyCode()) {
            case KeyEvent.KEYCODE_VOLUME_UP:
            case KeyEvent.KEYCODE_VOLUME_DOWN:
            case KeyEvent.KEYCODE_VOLUME_MUTE:
                return false;
            // «Назад» игру не закрывает: ребёнок задевает эту кнопку и жест. Выход есть в
            // настройках взрослого.
            case KeyEvent.KEYCODE_BACK:
                return true;
            default:
                return super.dispatchKeyEvent(event);
        }
    }
//% END

//% MAIN_ACTIVITY_ON_CREATE
        // Кнопки громкости меняют громкость игры, даже когда она молчит.
        setVolumeControlStream(android.media.AudioManager.STREAM_MUSIC);
//% END
