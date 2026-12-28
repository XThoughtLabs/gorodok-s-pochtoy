package gorodok.update;

import android.app.Activity;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.PackageInstaller;
import android.net.ConnectivityManager;
import android.net.NetworkCapabilities;
import android.os.Build;
import android.util.Log;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.security.SecureRandom;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * Hands the downloaded game over to the system, which asks the adult and installs it.
 *
 * The system itself refuses a file that is signed with another key or is older.
 * ASCII only in this file: javac in the build image refuses any other letter.
 */
public final class Install {
    /** What state() answers. */
    public static final int NOTHING = 0;
    public static final int GOING = 1;
    public static final int REFUSED = 2;
    public static final int FAILED = 3;
    /** To this the answer of the system is added when it did not install the game. */
    public static final int ANSWER = 100;

    private static final String TAG = "SAPP";

    private final Activity activity;
    /** Every try has its own state: a late thread cannot touch the next one. */
    private volatile AtomicInteger current = new AtomicInteger(NOTHING);
    /** Listens to the answers of the system. Used by the main thread only. */
    private BroadcastReceiver receiver;

    public Install(Activity activity) {
        this.activity = activity;
    }

    public int state() {
        return current.get();
    }

    /** The network that costs nothing: usually Wi-Fi. */
    public boolean freeNetwork() {
        try {
            ConnectivityManager manager =
                    (ConnectivityManager) activity.getSystemService(Context.CONNECTIVITY_SERVICE);
            NetworkCapabilities now =
                    manager.getNetworkCapabilities(manager.getActiveNetwork());
            return now != null
                    && now.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
                    && now.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED);
        } catch (RuntimeException e) {
            Log.w(TAG, "obnovlenie: " + e);
            return false;
        }
    }

    public void start(final String path) {
        final AtomicInteger mine = new AtomicInteger(GOING);
        current = mine;
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                // Nobody can guess the name, so no other program can answer for the system.
                final String action = activity.getPackageName() + ".UPDATE."
                        + Long.toHexString(new SecureRandom().nextLong());
                listen(action, mine);
                Thread worker = new Thread("gorodok-install") {
                    @Override
                    public void run() {
                        try {
                            hand(new File(path), action);
                        } catch (Throwable e) {
                            Log.w(TAG, "obnovlenie: " + e);
                            mine.set(FAILED);
                        }
                    }
                };
                worker.start();
            }
        });
    }

    private void listen(String action, final AtomicInteger mine) {
        forget();
        receiver = new BroadcastReceiver() {
            @Override
            public void onReceive(Context context, Intent answer) {
                heard(answer, mine);
            }
        };
        IntentFilter filter = new IntentFilter(action);
        if (Build.VERSION.SDK_INT >= 33) {
            activity.registerReceiver(receiver, filter, Context.RECEIVER_NOT_EXPORTED);
        } else {
            activity.registerReceiver(receiver, filter);
        }
    }

    /** A new try begins. */
    private void forget() {
        if (receiver != null) {
            activity.unregisterReceiver(receiver);
            receiver = null;
        }
    }

    @SuppressWarnings("deprecation")
    private void heard(Intent answer, AtomicInteger mine) {
        int status = answer.getIntExtra(
                PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
        Log.i(TAG, "obnovlenie: otvet " + status + " "
                + answer.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE));
        switch (status) {
            case PackageInstaller.STATUS_PENDING_USER_ACTION:
                Intent question = answer.getParcelableExtra(Intent.EXTRA_INTENT);
                try {
                    activity.startActivity(question);
                } catch (RuntimeException e) {
                    Log.w(TAG, "obnovlenie: " + e);
                    mine.set(FAILED);
                }
                break;
            case PackageInstaller.STATUS_SUCCESS:
                mine.set(NOTHING);
                break;
            case PackageInstaller.STATUS_FAILURE_ABORTED:
                mine.set(REFUSED);
                break;
            default:
                mine.set(ANSWER + status);
        }
    }

    private void hand(File apk, String action) throws IOException {
        PackageInstaller installer = activity.getPackageManager().getPackageInstaller();
        // What an earlier try left behind only takes room.
        for (PackageInstaller.SessionInfo old : installer.getMySessions()) {
            try {
                installer.abandonSession(old.getSessionId());
            } catch (RuntimeException e) {
                Log.w(TAG, "obnovlenie: " + e);
            }
        }
        PackageInstaller.SessionParams params = new PackageInstaller.SessionParams(
                PackageInstaller.SessionParams.MODE_FULL_INSTALL);
        params.setAppPackageName(activity.getPackageName());
        params.setSize(apk.length());
        int id = installer.createSession(params);
        try (PackageInstaller.Session session = installer.openSession(id)) {
            try (InputStream in = new FileInputStream(apk);
                    OutputStream out = session.openWrite("gorodok", 0, apk.length())) {
                byte[] buffer = new byte[64 * 1024];
                int n;
                while ((n = in.read(buffer)) > 0) {
                    out.write(buffer, 0, n);
                }
                session.fsync(out);
            }
            // The system writes its answer into this message, so it must stay open to changes.
            int flags = Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0;
            Intent message = new Intent(action).setPackage(activity.getPackageName());
            PendingIntent answer = PendingIntent.getBroadcast(activity, id, message, flags);
            session.commit(answer.getIntentSender());
        }
    }
}
