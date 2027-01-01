package io.github.songkeys.lihua;

import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Context;
import android.net.Uri;
import android.provider.MediaStore;
import android.webkit.MimeTypeMap;
import java.io.File;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.file.Files;
import java.util.Locale;

/** What the user has downloaded. An app may add to that without asking them, from Android 10 on. */
final class Downloads {
    /** Puts copies of files there. Android gives a number to one whose name is taken. */
    static void add(Context app, String[] paths) throws IOException {
        ContentResolver downloads = app.getContentResolver();
        for (String path : paths) {
            File file = new File(path);
            String name = file.getName();
            String end = name.substring(name.lastIndexOf('.') + 1).toLowerCase(Locale.ROOT);
            ContentValues about = new ContentValues();
            about.put(MediaStore.Downloads.DISPLAY_NAME, name);
            about.put(MediaStore.Downloads.MIME_TYPE, MimeTypeMap.getSingleton().getMimeTypeFromExtension(end));
            Uri place = downloads.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, about);
            try (OutputStream to = downloads.openOutputStream(place)) {
                Files.copy(file.toPath(), to);
            }
        }
    }
}
