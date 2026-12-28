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
import android.webkit.CookieManager;
import android.webkit.GeolocationPermissions;
import android.webkit.PermissionRequest;
import android.webkit.SslErrorHandler;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.WebSettings;
import android.webkit.WebStorage;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.ScrollView;
import android.widget.Toast;
import java.net.URI;

/**
 * Android control-only shell. The UI is provided by the chosen HTTP(S) UULink server.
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
    private String homeNotice="";
    private boolean failedPage;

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
        ScrollView scroll=new ScrollView(this);scroll.setFillViewport(true);scroll.addView(card,new ScrollView.LayoutParams(-1,-2));
        root.addView(scroll,new LinearLayout.LayoutParams(-1,0,1));
        TextView kicker=text("UULINK  ·  ANDROID",14,GREEN);card.addView(kicker);
        TextView title=text("远程连接",32,DARK);title.setPadding(0,dp(12),0,dp(12));card.addView(title);
        TextView desc=text("控制已授权的电脑。填写你自己部署并信任的 HTTP 或 HTTPS 服务地址，登录后选择设备。",16,DARK);desc.setLineSpacing(dp(3),1);card.addView(desc);
        EditText server=new EditText(this);server.setSingleLine(true);server.setInputType(android.text.InputType.TYPE_CLASS_TEXT|android.text.InputType.TYPE_TEXT_VARIATION_URI);
        server.setHint("http://192.168.1.10:9527 或 https://域名");server.setText(prefs.getString("origin",""));LinearLayout.LayoutParams inputLp = new LinearLayout.LayoutParams(-1,dp(54));inputLp.topMargin=dp(24);card.addView(server,inputLp);
        Button connect=button("连接服务器");connect.setTextColor(Color.WHITE);connect.setBackgroundTintList(android.content.res.ColorStateList.valueOf(GREEN));LinearLayout.LayoutParams btnLp = new LinearLayout.LayoutParams(-1,dp(50));btnLp.topMargin=dp(12);card.addView(connect,btnLp);
        if(!homeNotice.isEmpty()){
            TextView notice=text(homeNotice,14,GREEN);notice.setPadding(0,dp(12),0,0);card.addView(notice);
        }
        TextView safety=text("HTTPS 推荐 · HTTP 需确认风险 · 不保存密码",13,DARK);safety.setPadding(0,dp(18),0,0);card.addView(safety);
        connect.setOnClickListener(v -> {
            try {
                URI uri=OriginPolicy.validateOrigin(server.getText().toString().trim());
                if(OriginPolicy.isHttp(uri)){
                    new AlertDialog.Builder(this).setTitle("HTTP 明文连接")
                        .setMessage(uri.toString()+"\n账号密码和远控数据可能被网络中的第三方读取或篡改。仅建议可信内网或 VPN 使用。")
                        .setNegativeButton("取消",null).setPositiveButton("仍然连接",(d,w)->openApproved(uri)).show();
                }else openApproved(uri);
            } catch(Exception ex) {server.setError("请填写有效的 HTTP 或 HTTPS 服务地址，禁止嵌入密码或路径");}
        });
    }
    private void openApproved(URI uri){
        String old=prefs.getString("origin","");
        if(!old.equals(uri.toString()))clearSessionStorage();
        prefs.edit().putString("origin",uri.toString()).apply();homeNotice="";open(uri);
    }
    private String connectionLabel(URI origin){return (OriginPolicy.isHttp(origin)?"HTTP 明文 · ":"")+origin.getAuthority();}
    private boolean sameOrigin(Uri u) { return OriginPolicy.sameOrigin(approvedOrigin,u.toString()); }
    @SuppressWarnings("SetJavaScriptEnabled")
    private void open(URI origin) {
        approvedOrigin=origin;newRoot();
        LinearLayout bar=new LinearLayout(this);bar.setGravity(Gravity.CENTER_VERTICAL);bar.setPadding(dp(8),dp(4),dp(8),dp(4));bar.setBackgroundColor(Color.WHITE);
        status=text(connectionLabel(origin),14,OriginPolicy.isHttp(origin)?Color.rgb(146,64,14):DARK);bar.addView(status,new LinearLayout.LayoutParams(0,-2,1));
        Button reload=button("刷新");bar.addView(reload);Button stop=button("退出连接");bar.addView(stop);root.addView(bar,new LinearLayout.LayoutParams(-1,dp(50)));
        web=new WebView(this);web.setBackgroundColor(BG);root.addView(web,new LinearLayout.LayoutParams(-1,0,1));
        WebSettings s=web.getSettings();s.setUserAgentString(s.getUserAgentString()+" UULinkAndroidController/0.4.1");s.setJavaScriptEnabled(true);s.setDomStorageEnabled(true);s.setAllowFileAccess(false);s.setAllowContentAccess(false);s.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);s.setGeolocationEnabled(false);s.setSafeBrowsingEnabled(true);s.setSupportMultipleWindows(false);s.setJavaScriptCanOpenWindowsAutomatically(false);
        CookieManager.getInstance().setAcceptThirdPartyCookies(web,false);
        web.setWebChromeClient(new WebChromeClient(){
            @Override public void onPermissionRequest(PermissionRequest req){req.deny();}
            @Override public void onGeolocationPermissionsShowPrompt(String o,GeolocationPermissions.Callback cb){cb.invoke(o,false,false);}
        });
        failedPage=false;
        web.setWebViewClient(new WebViewClient(){
            @Override public boolean shouldOverrideUrlLoading(WebView w,WebResourceRequest req){
                if(sameOrigin(req.getUrl()))return false;
                Toast.makeText(MainActivity.this,"已阻止跳转到其他服务地址",Toast.LENGTH_SHORT).show();return true;
            }
            @Override public void onPageStarted(WebView w,String url,android.graphics.Bitmap icon){failedPage=false;status.setText(OriginPolicy.isHttp(origin)?"HTTP 明文 · 正在连接…":"正在连接…");}
            @Override public void onReceivedSslError(WebView w,SslErrorHandler handler,SslError error){handler.cancel();failedPage=true;status.setText("证书校验失败");}
            @Override public void onReceivedError(WebView w,WebResourceRequest req,WebResourceError error){if(req.isForMainFrame()){failedPage=true;status.setText("连接失败 · 请检查地址和网络");}}
            @Override public void onReceivedHttpError(WebView w,WebResourceRequest req,WebResourceResponse response){
                if(req.isForMainFrame()){failedPage=true;status.setText("HTTP "+response.getStatusCode());}
            }
            @Override public void onPageFinished(WebView w,String url){
                if(!failedPage&&sameOrigin(Uri.parse(url)))status.setText(connectionLabel(origin));
            }
            @Override public boolean onRenderProcessGone(WebView w,RenderProcessGoneDetail detail){
                if(w==web){View parent=(View)w.getParent();if(parent instanceof LinearLayout)((LinearLayout)parent).removeView(w);web=null;w.destroy();clearSessionStorage();homeNotice="网页渲染进程已结束。请重新连接并登录。";home();}
                return true;
            }
        });
        reload.setOnClickListener(v->new AlertDialog.Builder(this).setTitle("刷新页面？")
            .setMessage("刷新可能结束当前远控会话。").setNegativeButton("取消",null)
            .setPositiveButton("刷新",(d,w)->{if(web!=null)web.reload();}).show());
        stop.setOnClickListener(v->confirmDisconnect());
        web.loadUrl(origin.toString());
    }
    private void confirmDisconnect(){
        new AlertDialog.Builder(this).setTitle("结束连接？").setMessage("关闭当前控制页面并清除本应用的网页登录状态。")
            .setNegativeButton("取消",null).setPositiveButton("结束连接",(d,w)->{homeNotice="已退出连接，网页登录状态已清除。";disposeWeb(true);home();}).show();
    }
    private void clearSessionStorage(){
        WebStorage.getInstance().deleteAllData();CookieManager.getInstance().removeAllCookies(null);CookieManager.getInstance().flush();
    }
    private void disposeWeb(boolean clear){
        if(web!=null){View parent=(View)web.getParent();if(parent instanceof LinearLayout)((LinearLayout)parent).removeView(web);web.stopLoading();web.onPause();web.removeAllViews();web.destroy();web=null;}
        if(clear) clearSessionStorage();
    }
    @Override protected void onStop(){
        // Never retain a control session in a background WebView. Return to an explicit
        // connection entry on foreground, keeping only the user-approved server URL.
        if(web!=null){homeNotice="离开前台后已关闭远控页面。请重新连接并登录。";disposeWeb(true);home();}
        super.onStop();
    }
    @Override protected void onDestroy(){disposeWeb(true);super.onDestroy();}
}
