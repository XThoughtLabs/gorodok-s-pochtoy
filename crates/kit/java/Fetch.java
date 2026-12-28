package gorodok.update;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.security.MessageDigest;
import java.util.concurrent.atomic.AtomicLong;

/**
 * Downloads one file in its own thread. The game asks how it goes.
 *
 * ASCII only in this file: javac in the build image refuses any other letter.
 * Nothing here is Android's own, so the test runs it on a plain Java machine.
 */
public final class Fetch {
    /** What progress() answers besides the number of bytes. */
    public static final long DONE = -1;
    public static final long FAILED = -2;

    /** This much is written before the disk is asked to finish: the save must not wait long. */
    private static final int PIECE = 4 * 1024 * 1024;

    /** Every download has its own counter: a late thread cannot touch the next one. */
    private volatile AtomicLong current = new AtomicLong(FAILED);

    /**
     * Starts a download. The file appears at the path only when it is whole.
     *
     * @param limit no more bytes than this are taken
     * @param sha256 the sum the file must have, or an empty string
     */
    public void start(
            final String address, final String path, final long limit, final String sha256) {
        final AtomicLong mine = new AtomicLong(0);
        current = mine;
        Thread worker = new Thread("gorodok-update") {
            @Override
            public void run() {
                long answer = FAILED;
                try {
                    load(address, new File(path), limit, sha256, mine);
                    answer = DONE;
                } catch (Throwable e) {
                    // Even without memory only the download fails, not the game.
                    System.err.println("obnovlenie: " + e);
                } finally {
                    mine.set(answer);
                }
            }
        };
        worker.setDaemon(true);
        // The child plays meanwhile: the picture goes first.
        worker.setPriority(Thread.MIN_PRIORITY);
        worker.start();
    }

    /** Bytes so far, DONE or FAILED. */
    public long progress() {
        return current.get();
    }

    private static void load(
            String address, File to, long limit, String sha256, AtomicLong progress)
            throws Exception {
        File part = new File(to.getPath() + ".part");
        // The download, the copy that the system makes, and the installed game.
        if (to.getAbsoluteFile().getParentFile().getUsableSpace() < 3 * limit) {
            throw new IOException("no room");
        }
        HttpURLConnection line = (HttpURLConnection) new URL(address).openConnection();
        try {
            line.setConnectTimeout(20000);
            line.setReadTimeout(30000);
            line.setUseCaches(false);
            // The usual name would tell the server the model of the tablet.
            line.setRequestProperty("User-Agent", "gorodok");
            line.setRequestProperty("Accept-Encoding", "identity");
            int code = line.getResponseCode();
            if (code != HttpURLConnection.HTTP_OK) {
                throw new IOException("answer " + code);
            }
            String sum = save(line.getInputStream(), part, limit, progress);
            // A line that broke off may look like the end of the file.
            long whole = line.getContentLengthLong();
            if (whole >= 0 && whole != part.length()) {
                throw new IOException("cut at " + part.length() + " of " + whole);
            }
            if (!sha256.isEmpty() && !sha256.equalsIgnoreCase(sum)) {
                throw new IOException("wrong sum " + sum);
            }
            if (!part.renameTo(to)) {
                throw new IOException("cannot rename");
            }
        } finally {
            line.disconnect();
            // After a success there is nothing to delete.
            part.delete();
        }
    }

    /** Writes the file down to the disk and returns its SHA-256. */
    private static String save(InputStream in, File part, long limit, AtomicLong progress)
            throws Exception {
        MessageDigest digest = MessageDigest.getInstance("SHA-256");
        byte[] buffer = new byte[64 * 1024];
        long total = 0;
        long safe = 0;
        try (FileOutputStream out = new FileOutputStream(part)) {
            int n;
            while ((n = in.read(buffer)) > 0) {
                total += n;
                if (total > limit) {
                    throw new IOException("too long");
                }
                out.write(buffer, 0, n);
                digest.update(buffer, 0, n);
                progress.set(total);
                if (total - safe >= PIECE) {
                    out.getFD().sync();
                    safe = total;
                }
            }
            out.getFD().sync();
        }
        StringBuilder sum = new StringBuilder();
        for (byte b : digest.digest()) {
            sum.append(Character.forDigit((b >> 4) & 15, 16));
            sum.append(Character.forDigit(b & 15, 16));
        }
        return sum.toString();
    }
}
