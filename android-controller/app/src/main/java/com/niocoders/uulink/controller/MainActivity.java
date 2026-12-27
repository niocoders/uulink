package com.niocoders.uulink.controller;

import androidx.activity.ComponentActivity;
import androidx.activity.OnBackPressedCallback;
import android.app.AlertDialog;
import android.content.SharedPreferences;
import android.graphics.Color;
import android.net.Uri;
import android.net.http.SslError;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.view.WindowInsets;
import android.webkit.CookieManager;
import android.webkit.GeolocationPermissions;
import android.webkit.PermissionRequest;
import android.webkit.SslErrorHandler;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebStorage;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;
import java.net.URI;
import java.util.Locale;

/**
 * Android control-only shell. The UI is provided by the chosen HTTPS UULink server.
 * No JavaScript bridge, credential injection, screen capture or accessibility permissions.
 */
public final class MainActivity extends ComponentActivity {
    private static final int GREEN = Color.rgb(0,143,103);
    private static final int DARK = Color.rgb(18,47,40);
    private static final int BG = Color.rgb(245,249,247);
    private SharedPreferences prefs;
    private LinearLayout root;
    private WebView web;
    private URI approvedOrigin;
    private TextView status;

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        prefs = getSharedPreferences("server", MODE_PRIVATE);
        home();
        getOnBackPressedDispatcher().addCallback(this,new OnBackPressedCallback(true){
            @Override public void handleOnBackPressed(){if(web!=null)confirmDisconnect();else finish();}
        });
    }
    private int dp(float n) { return (int)(n * getResources().getDisplayMetrics().density + .5f); }
    private TextView text(String value, float sp, int color) {
        TextView v = new TextView(this); v.setText(value); v.setTextSize(sp); v.setTextColor(color); return v;
    }
    private Button button(String title) {
        Button b = new Button(this); b.setText(title); b.setAllCaps(false); b.setMinHeight(dp(48)); return b;
    }
    private void newRoot() {
        root = new LinearLayout(this); root.setOrientation(LinearLayout.VERTICAL); root.setBackgroundColor(BG);
        root.setOnApplyWindowInsetsListener((v,insets) -> {
            v.setPadding(0,insets.getSystemWindowInsetTop(),0,insets.getSystemWindowInsetBottom());
            return insets;
        });
        setContentView(root); root.requestApplyInsets();
    }
    private void home() {
        disposeWeb(false);
        approvedOrigin = null;
        newRoot();
        LinearLayout card = new LinearLayout(this);card.setOrientation(LinearLayout.VERTICAL);
        card.setPadding(dp(24),dp(38),dp(24),dp(20));
        root.addView(card,new LinearLayout.LayoutParams(-1,0,1));
        TextView kicker=text("UULINK  ·  ANDROID",14,GREEN);card.addView(kicker);
        TextView title=text("远程连接",32,DARK);title.setPadding(0,dp(12),0,dp(12));card.addView(title);
        TextView desc=text("控制已授权的电脑。填写你自己部署并信任的 HTTPS 服务地址，登录后选择设备。",16,DARK);desc.setLineSpacing(dp(3),1);card.addView(desc);
        EditText server=new EditText(this);server.setSingleLine(true);server.setInputType(android.text.InputType.TYPE_CLASS_TEXT|android.text.InputType.TYPE_TEXT_VARIATION_URI);
        server.setHint("https://desk.example.com");server.setText(prefs.getString("origin",""));LinearLayout.LayoutParams inputLp = new LinearLayout.LayoutParams(-1,dp(54));inputLp.topMargin=dp(24);card.addView(server,inputLp);
        Button connect=button("连接服务器");connect.setTextColor(Color.WHITE);connect.setBackgroundTintList(android.content.res.ColorStateList.valueOf(GREEN));LinearLayout.LayoutParams btnLp = new LinearLayout.LayoutParams(-1,dp(50));btnLp.topMargin=dp(12);card.addView(connect,btnLp);
        TextView safety=text("仅 HTTPS · 不保存服务器密码 · 无手机被控权限",13,DARK);safety.setPadding(0,dp(18),0,0);card.addView(safety);
        connect.setOnClickListener(v -> {
            try {
                URI uri=validateOrigin(server.getText().toString().trim());
                String old=prefs.getString("origin","");
                if(!old.equals(uri.toString())) clearSessionStorage();
                prefs.edit().putString("origin",uri.toString()).apply();open(uri);
            } catch(Exception ex) {server.setError("请填写有效的 HTTPS 服务地址，禁止嵌入密码或路径");}
        });
    }
    static URI validateOrigin(String raw) throws Exception {
        URI p=new URI(raw);
        if (!"https".equalsIgnoreCase(p.getScheme())||p.getHost()==null||p.getUserInfo()!=null||
                p.getRawQuery()!=null||p.getFragment()!=null||(p.getPath()!=null&&!p.getPath().isEmpty()&&!"/".equals(p.getPath())))
            throw new IllegalArgumentException("Not a trusted HTTPS origin");
        int port=p.getPort();
        if(port==0||port>65535)throw new IllegalArgumentException("Invalid port");
        return new URI("https",null,p.getHost().toLowerCase(Locale.ROOT),port==443?-1:port,"/",null,null);
    }
    private boolean sameOrigin(Uri u) {
        try {
            URI p = new URI(u.toString());
            if(!"https".equalsIgnoreCase(p.getScheme())||p.getHost()==null||p.getUserInfo()!=null)return false;
            int ap=approvedOrigin.getPort()<0?443:approvedOrigin.getPort();
            int bp=p.getPort()<0?443:p.getPort();
            return approvedOrigin.getHost().equalsIgnoreCase(p.getHost())&&ap==bp;
        }catch(Exception e){return false;}
    }
    @SuppressWarnings("SetJavaScriptEnabled")
    private void open(URI origin) {
        approvedOrigin=origin;newRoot();
        LinearLayout bar=new LinearLayout(this);bar.setGravity(Gravity.CENTER_VERTICAL);bar.setPadding(dp(8),dp(4),dp(8),dp(4));bar.setBackgroundColor(Color.WHITE);
        status=text(origin.getHost(),14,DARK);bar.addView(status,new LinearLayout.LayoutParams(0,-2,1));
        Button reload=button("刷新");bar.addView(reload);Button stop=button("退出连接");bar.addView(stop);root.addView(bar,new LinearLayout.LayoutParams(-1,dp(58)));
        web=new WebView(this);web.setBackgroundColor(BG);root.addView(web,new LinearLayout.LayoutParams(-1,0,1));
        WebSettings s=web.getSettings();s.setJavaScriptEnabled(true);s.setDomStorageEnabled(true);s.setAllowFileAccess(false);s.setAllowContentAccess(false);s.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);s.setGeolocationEnabled(false);s.setSafeBrowsingEnabled(true);s.setSupportMultipleWindows(false);s.setJavaScriptCanOpenWindowsAutomatically(false);
        CookieManager.getInstance().setAcceptThirdPartyCookies(web,false);
        web.setWebChromeClient(new WebChromeClient(){
            @Override public void onPermissionRequest(PermissionRequest req){req.deny();}
            @Override public void onGeolocationPermissionsShowPrompt(String o,GeolocationPermissions.Callback cb){cb.invoke(o,false,false);}
        });
        web.setWebViewClient(new WebViewClient(){
            @Override public boolean shouldOverrideUrlLoading(WebView w,WebResourceRequest req){
                if(sameOrigin(req.getUrl()))return false;
                Toast.makeText(MainActivity.this,"已阻止跳转到其他服务地址",Toast.LENGTH_SHORT).show();return true;
            }
            @Override public void onReceivedSslError(WebView w,SslErrorHandler handler,SslError error){handler.cancel();status.setText("证书校验失败");}
            @Override public void onReceivedError(WebView w,WebResourceRequest req,WebResourceError error){if(req.isForMainFrame())status.setText("连接失败 · 请检查 HTTPS");}
            @Override public void onPageFinished(WebView w,String url){
                if(sameOrigin(Uri.parse(url)))status.setText(origin.getHost());
            }
        });
        reload.setOnClickListener(v->{if(web!=null)web.reload();});
        stop.setOnClickListener(v->confirmDisconnect());
        web.loadUrl(origin.toString());
    }
    private void confirmDisconnect(){
        new AlertDialog.Builder(this).setTitle("结束连接？").setMessage("关闭当前控制页面并清除本应用的网页登录状态。")
            .setNegativeButton("取消",null).setPositiveButton("结束连接",(d,w)->{disposeWeb(true);home();}).show();
    }
    private void clearSessionStorage(){
        WebStorage.getInstance().deleteAllData();CookieManager.getInstance().removeAllCookies(null);CookieManager.getInstance().flush();
    }
    private void disposeWeb(boolean clear){
        if(web!=null){View parent=(View)web.getParent();if(parent instanceof LinearLayout)((LinearLayout)parent).removeView(web);web.stopLoading();web.loadUrl("about:blank");web.destroy();web=null;}
        if(clear) clearSessionStorage();
    }
    @Override protected void onDestroy(){disposeWeb(false);super.onDestroy();}
}
