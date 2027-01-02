package io.github.songkeys.lihua;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Person;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ShortcutInfo;
import android.content.pm.ShortcutManager;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Typeface;
import android.graphics.drawable.Icon;
import android.icu.text.DateIntervalFormat;
import android.icu.util.DateInterval;
import android.icu.util.TimeZone;
import android.icu.util.ULocale;
import android.net.Uri;
import android.os.Build;
import android.service.notification.StatusBarNotification;
import android.text.SpannableStringBuilder;
import android.text.style.StyleSpan;
import android.util.Base64;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/** What Android shows for Lihua: a notification for each conversation, and one sound for all that came at once. */
final class Notices {
    /** The channel, the group, and the tag of what holds that together. The others go by their conversation. */
    private static final String MAIL = "mail";
    private static final int ID = 1;

    static void show(Context app, String channel, String notices) throws JSONException {
        NotificationManager manager = manager(app);
        manager.createNotificationChannel(new NotificationChannel(MAIL, channel, NotificationManager.IMPORTANCE_DEFAULT));
        JSONArray all = new JSONArray(notices);
        for (int i = 0; i < all.length(); i++) {
            JSONObject it = all.getJSONObject(i);
            String id = it.getString("id"), title = it.getString("title"), subject = it.getString("subject");
            CharSequence words = words(subject, it.getString("text"));
            byte[] png = it.isNull("face") ? new byte[0] : Base64.decode(it.getString("face"), Base64.DEFAULT);
            Bitmap face = BitmapFactory.decodeByteArray(png, 0, png.length);
            // Folded, it shows what the letter is called, but not how it begins.
            Notification.Builder notice = notice(app, link(app, id))
                    .setContentTitle(title)
                    .setContentText(subject)
                    .setWhen(it.getLong("at"));
            boolean human = !it.isNull("sender") && !it.getJSONObject("sender").getBoolean("machine");
            if (human && face != null && Build.VERSION.SDK_INT >= 30) {
                notice.setShortcutId(converse(app, id, title, face))
                        .setStyle(new Notification.MessagingStyle(named(channel, null))
                                .addMessage(words, it.getLong("at"), named(title, face)));
            } else {
                notice.setLargeIcon(face).setStyle(new Notification.BigTextStyle().bigText(words));
            }
            // It would offer to copy a code beside that.
            if (Build.VERSION.SDK_INT >= 29) notice.setAllowSystemGeneratedContextualActions(false);
            JSONArray buttons = it.getJSONArray("buttons");
            for (int j = 0; j < buttons.length(); j++) {
                JSONObject button = buttons.getJSONObject(j);
                // Whoever has the locked phone in their hands may not write to somebody, and Android 11 cannot see to that.
                if (Build.VERSION.SDK_INT >= 31 || !button.getBoolean("sends")) notice.addAction(button(app, id, button));
            }
            manager.notify(id, ID, notice.build());
            // From here on Android keeps what it needs of that for as long as the notification lies there. Whoever holds the
            // app's icon does not have to find the names of people there.
            app.getSystemService(ShortcutManager.class).removeDynamicShortcuts(Collections.singletonList(id));
        }
        Intent open = app.getPackageManager().getLaunchIntentForPackage(app.getPackageName());
        manager.notify(MAIL, ID, notice(app, open).setGroupSummary(true).build());
    }

    /**
     * Has Android take a notification for part of a conversation with somebody: only then is their face its picture, with the
     * app's icon at the corner. That has to be known to it under an id first.
     */
    private static String converse(Context app, String id, String title, Bitmap face) {
        app.getSystemService(ShortcutManager.class).pushDynamicShortcut(new ShortcutInfo.Builder(app, id)
                .setLongLived(true)
                .setShortLabel(title)
                .setIcon(Icon.createWithBitmap(face))
                .setPerson(named(title, face))
                .setIntent(link(app, id))
                .build());
        return id;
    }

    private static Person named(String name, Bitmap face) {
        return new Person.Builder().setName(name).setIcon(face == null ? null : Icon.createWithBitmap(face)).build();
    }

    private static Notification.Action button(Context app, String id, JSONObject it) throws JSONException {
        String way = it.getString("id");
        PendingIntent press = it.getBoolean("front")
                ? PendingIntent.getActivity(app, 0, link(app, id + "/" + way), PendingIntent.FLAG_IMMUTABLE)
                : Buttons.press(app, id, way);
        Notification.Action.Builder button = new Notification.Action.Builder(null, it.getString("label"), press);
        if (Build.VERSION.SDK_INT >= 31) button.setAuthenticationRequired(it.getBoolean("sends"));
        return button.build();
    }

    /** The app follows it as it does one from elsewhere. */
    private static Intent link(Context app, String to) {
        return new Intent(Intent.ACTION_VIEW, Uri.parse("lihua://" + to)).setPackage(app.getPackageName());
    }

    private static Notification.Builder notice(Context app, Intent open) {
        // NSH draws it from the outline that is the app's icon in one color.
        int icon = app.getResources().getIdentifier("nsh_notification_icon", "drawable", app.getPackageName());
        return new Notification.Builder(app, MAIL)
                .setSmallIcon(icon)
                .setCategory(Notification.CATEGORY_EMAIL)
                .setShowWhen(true)
                .setAutoCancel(true)
                .setGroup(MAIL)
                .setGroupAlertBehavior(Notification.GROUP_ALERT_SUMMARY)
                .setContentIntent(PendingIntent.getActivity(app, 0, open, PendingIntent.FLAG_IMMUTABLE));
    }

    /** What a letter is called has a line of its own. It stands out, but after Android 15 only in a conversation. */
    private static CharSequence words(String subject, String text) {
        SpannableStringBuilder words = new SpannableStringBuilder(subject);
        words.setSpan(new StyleSpan(Typeface.BOLD), 0, words.length(), 0);
        return text.isEmpty() ? words : words.append("\n").append(text);
    }

    /** What still lies there, by its ids with spaces between them. */
    static String lying(Context app) {
        return String.join(" ", ids(app));
    }

    /** Takes some of these away. */
    static void take(Context app, String over) {
        // Android is not done with it at once, so it would still name them after that.
        List<String> left = ids(app);
        for (String id : over.split(" ")) {
            manager(app).cancel(id, ID);
            left.remove(id);
        }
        // It holds nothing together any more.
        if (left.isEmpty()) manager(app).cancel(MAIL, ID);
    }

    private static List<String> ids(Context app) {
        List<String> ids = new ArrayList<>();
        for (StatusBarNotification it : manager(app).getActiveNotifications()) {
            if (MAIL.equals(it.getNotification().getChannelId()) && !MAIL.equals(it.getTag())) ids.add(it.getTag());
        }
        return ids;
    }

    static void copy(Context app, String text) {
        app.getSystemService(ClipboardManager.class).setPrimaryClip(ClipData.newPlainText("", text));
    }

    private static NotificationManager manager(Context app) {
        return app.getSystemService(NotificationManager.class);
    }

    /** From when to when something takes place, or on which days in UTC. */
    static String time(String locale, long from, long to, boolean days) {
        DateIntervalFormat format =
                DateIntervalFormat.getInstance(days ? "EEEMMMd" : "EEEMMMdjmm", ULocale.forLanguageTag(locale));
        format.setTimeZone(days ? TimeZone.getTimeZone("UTC") : TimeZone.getDefault());
        return format.format(new DateInterval(from, to));
    }
}
