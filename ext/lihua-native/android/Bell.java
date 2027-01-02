package io.github.songkeys.lihua;

import android.app.Activity;
import android.content.BroadcastReceiver;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.ServiceConnection;
import android.os.Bundle;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.Message;
import android.os.Messenger;
import android.os.RemoteException;
import java.util.UUID;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.TimeUnit;

/**
 * Lets a server ring when there is something to tell, by way of the line that Google's services keep open on most
 * phones. An app gets a bell there as a browser does for a page: for the key of whoever is to ring it, and without an
 * account at Google.
 */
public final class Bell extends BroadcastReceiver {
    @Override
    public void onReceive(Context context, Intent intent) {
        if (isOrderedBroadcast()) setResultCode(Activity.RESULT_OK);
        Visits.now(context.getApplicationContext());
    }

    /** Gets a new bell for this key, and says what it is called at Google. Null if there is none to be had. */
    static String hang(Context app, String key) throws InterruptedException {
        BlockingQueue<Bundle> answers = new ArrayBlockingQueue<>(1);
        Messenger here = new Messenger(new Handler(Looper.getMainLooper(), answer -> answers.offer(answer.getData())));
        ServiceConnection google = new ServiceConnection() {
            @Override
            public void onServiceConnected(ComponentName name, IBinder there) {
                Message ask = Message.obtain(null, 1, 1, 0);
                ask.replyTo = here;
                ask.setData(wanted(app, key));
                try {
                    new Messenger(there).send(ask);
                } catch (RemoteException gone) {
                    answers.offer(Bundle.EMPTY);
                }
            }

            @Override
            public void onServiceDisconnected(ComponentName name) {}
        };
        Intent register = new Intent("com.google.android.c2dm.intent.REGISTER").setPackage("com.google.android.gms");
        try {
            if (!app.bindService(register, google, Context.BIND_AUTO_CREATE)) return null;
            Bundle answer = answers.poll(20, TimeUnit.SECONDS);
            Bundle given = answer == null ? null : answer.getBundle("data");
            return given == null ? null : given.getString("registration_id");
        } finally {
            app.unbindService(google);
        }
    }

    private static Bundle wanted(Context app, String key) {
        Bundle wanted = new Bundle(), all = new Bundle();
        // All over the world a name is good for whoever has it first. Anybody else gets a bell that never rings.
        String name = "wp:" + UUID.randomUUID();
        wanted.putString("scope", "GCM");
        for (String it : new String[] {"sender", "subscription", "X-subscription"}) wanted.putString(it, key);
        for (String it : new String[] {"subtype", "X-subtype"}) wanted.putString(it, name);
        all.putString("pkg", app.getPackageName());
        all.putBundle("data", wanted);
        return all;
    }
}
