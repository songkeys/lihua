package io.github.songkeys.lihua;

import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;

/** Does what the buttons of a notification say, without the app coming up for it. */
public final class Buttons extends BroadcastReceiver {
    static PendingIntent press(Context app, String id, String way) {
        Intent press = new Intent(app, Buttons.class).setData(Uri.parse("lihua://" + id + "/" + way));
        return PendingIntent.getBroadcast(app, 0, press, PendingIntent.FLAG_IMMUTABLE);
    }

    @Override
    public void onReceive(Context context, Intent intent) {
        Context app = context.getApplicationContext();
        String id = intent.getData().getHost(), way = intent.getData().getLastPathSegment();
        // Whoever presses a button sees at once that it was pressed.
        Notices.take(app, id);
        PendingResult work = goAsync();
        new Thread(() -> {
            System.loadLibrary("nsh");
            deal(app, id, way);
            work.finish();
        }).start();
    }

    private static native void deal(Context app, String id, String way);
}
