package ai.storyteller.photocraft;

import android.app.NativeActivity;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.os.Bundle;
import android.provider.OpenableColumns;
import android.widget.Toast;
import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.io.OutputStream;

public class MainActivity extends NativeActivity {
    private static final int OPEN = 1, SAVE = 2;
    private byte[] pending;

    static { System.loadLibrary("photocraft_android"); }

    private static native void nativeOpened(String name, byte[] bytes);

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (state != null) return;
        if (getIntent().getData() != null) read(getIntent().getData());
        else openFiles(); // The in-app File > Open is not wired up yet.
    }

    @Override protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        read(intent.getData());
    }

    public void openFiles() {
        runOnUiThread(() -> startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT)
            .addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
            .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true), OPEN));
    }

    public void saveFile(String name, byte[] bytes) {
        runOnUiThread(() -> {
            if (pending != null) { toast("Finish the current save first"); return; }
            pending = bytes;
            startActivityForResult(new Intent(Intent.ACTION_CREATE_DOCUMENT)
                .addCategory(Intent.CATEGORY_OPENABLE).setType("application/octet-stream")
                .putExtra(Intent.EXTRA_TITLE, name), SAVE);
        });
    }

    @Override protected void onActivityResult(int request, int result, Intent data) {
        byte[] bytes = pending;
        if (request == SAVE) pending = null;
        if (result != RESULT_OK || data == null) return;
        if (request == SAVE && bytes != null) {
            try (OutputStream out = getContentResolver().openOutputStream(data.getData(), "wt")) {
                out.write(bytes);
                toast("Saved");
            } catch (Exception e) { toast("Save failed: " + e.getMessage()); }
        } else if (request == OPEN) {
            if (data.getClipData() != null) {
                for (int i = 0; i < data.getClipData().getItemCount(); i++) read(data.getClipData().getItemAt(i).getUri());
            } else read(data.getData());
        }
    }

    private void read(Uri uri) {
        if (uri == null) return;
        new Thread(() -> {
            String name = "image";
            try (Cursor c = getContentResolver().query(uri, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
                if (c != null && c.moveToFirst()) name = c.getString(0);
            } catch (Exception ignored) { }
            try (InputStream in = getContentResolver().openInputStream(uri)) {
                ByteArrayOutputStream out = new ByteArrayOutputStream();
                byte[] buffer = new byte[65536];
                for (int n; (n = in.read(buffer)) > 0; ) out.write(buffer, 0, n);
                nativeOpened(name, out.toByteArray());
            } catch (Exception | OutOfMemoryError e) { toast("Could not open " + name); }
        }).start();
    }

    private void toast(String text) {
        runOnUiThread(() -> Toast.makeText(this, text, Toast.LENGTH_LONG).show());
    }
}
