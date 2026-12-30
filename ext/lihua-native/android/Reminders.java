package io.github.songkeys.lihua;

import android.app.AlarmManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/** Wakes Lihua when a letter is back that the user had put off, and after the phone was started anew. */
public final class Reminders extends BroadcastReceiver {
    /**
     * Has Android do that at `at`, or no more if it is 0. The first alarm comes together with the next one of any app while
     * the phone is awake, and is ten minutes late at most. The second wakes it, but maybe up to an hour later. To the
     * minute is for clocks and calendars, and needs the user's leave.
     */
    static void plan(Context app, long at) {
        AlarmManager alarms = app.getSystemService(AlarmManager.class);
        PendingIntent awake = wake(app, 1), asleep = wake(app, 2);
        if (at == 0) {
            alarms.cancel(awake);
            alarms.cancel(asleep);
            return;
        }
        alarms.setWindow(AlarmManager.RTC, at, 10 * 60 * 1000, awake);
        alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, asleep);
    }

    private static PendingIntent wake(Context app, int which) {
        return PendingIntent.getBroadcast(app, which, new Intent(app, Reminders.class), PendingIntent.FLAG_IMMUTABLE);
    }

    @Override
    public void onReceive(Context context, Intent intent) {
        PendingResult work = goAsync();
        new Thread(() -> {
            System.loadLibrary("nsh");
            remind(context.getApplicationContext());
            work.finish();
        }).start();
    }

    private static native void remind(Context app);
}
