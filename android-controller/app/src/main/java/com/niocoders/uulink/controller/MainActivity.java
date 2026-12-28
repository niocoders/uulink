package com.niocoders.uulink.controller;

import androidx.activity.ComponentActivity;
import androidx.activity.OnBackPressedCallback;
import android.app.AlertDialog;
import android.content.SharedPreferences;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.content.res.ColorStateList;
import android.text.TextUtils;
import android.view.inputmethod.EditorInfo;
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
import android.widget.ImageView;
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
    // Match the shared web/desktop workspace rather than a different Android brand.
    private static final int BLUE = Color.rgb(36,76,215);
    private static final int DARK = Color.rgb(23,38,63);
    private static final int BODY = Color.rgb(70,86,109);
    private static final int MUTED = Color.rgb(104,121,145);
    private static final int BG = Color.rgb(247,248,250);
    private static final int BORDER = Color.rgb(225,229,236);
    private static final int INPUT_BORDER = Color.rgb(200,209,222);
    private static final int PALE_BLUE = Color.rgb(237,241,253);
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
    private GradientDrawable surface(int fill,int stroke,float radius) {
        GradientDrawable d=new GradientDrawable();d.setColor(fill);d.setCornerRadius(dp(radius));
        if(stroke!=Color.TRANSPARENT)d.setStroke(dp(1),stroke);
        return d;
    }
    private Button button(String title,boolean primary) {
        Button b=new Button(this);b.setText(title);b.setAllCaps(false);b.setTextSize(14);
        b.setTypeface(Typeface.create("sans-serif-medium",Typeface.NORMAL));
        b.setTextColor(primary?Color.WHITE:DARK);b.setMinHeight(dp(48));b.setMinimumHeight(dp(48));
        b.setMinWidth(0);b.setMinimumWidth(0);b.setStateListAnimator(null);
        b.setPadding(dp(12),0,dp(12),0);b.setBackgroundTintList(null);
        b.setBackground(new RippleDrawable(ColorStateList.valueOf(primary?0x30FFFFFF:0x20244CD7),
            surface(primary?BLUE:Color.WHITE,primary?Color.TRANSPARENT:INPUT_BORDER,6),surface(Color.WHITE,Color.TRANSPARENT,6)));
        return b;
    }
    private void newRoot() {
        root = new LinearLayout(this); root.setOrientation(LinearLayout.VERTICAL); root.setBackgroundColor(BG);
        root.setOnApplyWindowInsetsListener((v,insets) -> {
            v.setPadding(insets.getSystemWindowInsetLeft(),insets.getSystemWindowInsetTop(),insets.getSystemWindowInsetRight(),insets.getSystemWindowInsetBottom());
            return insets;
        });
        setContentView(root); root.requestApplyInsets();
    }
    private void home() {
        disposeWeb(false);
        approvedOrigin = null;
        newRoot();
        LinearLayout card = new LinearLayout(this);card.setOrientation(LinearLayout.VERTICAL);
        card.setPadding(dp(24),dp(24),dp(24),dp(20));
        ScrollView scroll=new ScrollView(this);scroll.setFillViewport(true);scroll.addView(card,new ScrollView.LayoutParams(-1,-2));
        root.addView(scroll,new LinearLayout.LayoutParams(-1,0,1));
        LinearLayout brand=new LinearLayout(this);brand.setGravity(Gravity.CENTER_VERTICAL);
        ImageView logo=new ImageView(this);logo.setImageResource(R.drawable.ic_uulink);logo.setContentDescription(null);
        brand.addView(logo,new LinearLayout.LayoutParams(dp(32),dp(32)));
        TextView brandName=text("UULink",17,DARK);brandName.setTypeface(Typeface.create("sans-serif-medium",Typeface.NORMAL));
        LinearLayout.LayoutParams brandLp=new LinearLayout.LayoutParams(0,-2,1);brandLp.leftMargin=dp(10);brand.addView(brandName,brandLp);
        TextView role=text("Android 控制端",12,MUTED);brand.addView(role);
        card.addView(brand,new LinearLayout.LayoutParams(-1,dp(40)));
        TextView title=text("连接到 UULink",29,DARK);title.setTypeface(Typeface.create("sans-serif-medium",Typeface.NORMAL));
        title.setPadding(0,dp(28),0,dp(8));card.addView(title);
        TextView desc=text("使用自己的远程服务，登录后选择已授权的设备。",15,BODY);desc.setLineSpacing(dp(3),1);card.addView(desc);

        LinearLayout panel=new LinearLayout(this);panel.setOrientation(LinearLayout.VERTICAL);panel.setPadding(dp(16),dp(16),dp(16),dp(16));panel.setBackground(surface(Color.WHITE,BORDER,8));
        LinearLayout.LayoutParams panelLp=new LinearLayout.LayoutParams(-1,-2);panelLp.topMargin=dp(26);card.addView(panel,panelLp);
        TextView label=text("服务地址",14,DARK);label.setTypeface(Typeface.create("sans-serif-medium",Typeface.NORMAL));panel.addView(label);
        EditText server=new EditText(this);server.setId(View.generateViewId());label.setLabelFor(server.getId());server.setSingleLine(true);server.setInputType(android.text.InputType.TYPE_CLASS_TEXT|android.text.InputType.TYPE_TEXT_VARIATION_URI);
        server.setImeOptions(EditorInfo.IME_ACTION_GO);server.setTextSize(15);server.setTextColor(DARK);server.setHintTextColor(MUTED);
        server.setPadding(dp(12),0,dp(12),0);server.setBackground(surface(Color.WHITE,INPUT_BORDER,6));
        server.setHint("https://域名 或 http://IP:端口");server.setText(prefs.getString("origin",""));
        LinearLayout.LayoutParams inputLp=new LinearLayout.LayoutParams(-1,dp(52));inputLp.topMargin=dp(8);panel.addView(server,inputLp);
        TextView help=text("支持 HTTP / HTTPS；需填写完整地址，不含路径。",12,MUTED);help.setPadding(0,dp(8),0,0);panel.addView(help);
        Button connect=button("连接服务器",true);
        LinearLayout.LayoutParams btnLp=new LinearLayout.LayoutParams(-1,dp(48));btnLp.topMargin=dp(16);panel.addView(connect,btnLp);
        server.setOnEditorActionListener((v,action,event)->{
            if(action==EditorInfo.IME_ACTION_GO){connect.performClick();return true;}return false;
        });
        if(!homeNotice.isEmpty()){
            TextView notice=text(homeNotice,14,BLUE);notice.setPadding(0,dp(14),0,0);card.addView(notice);
        }
        LinearLayout safety=new LinearLayout(this);safety.setOrientation(LinearLayout.VERTICAL);safety.setPadding(dp(12),dp(12),dp(12),dp(12));safety.setBackground(surface(PALE_BLUE,Color.TRANSPARENT,6));
        TextView safetyTitle=text("连接安全",13,DARK);safetyTitle.setTypeface(Typeface.create("sans-serif-medium",Typeface.NORMAL));safety.addView(safetyTitle);
        TextView safetyDesc=text("推荐 HTTPS；HTTP 明文连接必须另行确认风险。本应用不会保存网页登录密码。",12,BODY);safetyDesc.setLineSpacing(dp(2),1);safetyDesc.setPadding(0,dp(4),0,0);safety.addView(safetyDesc);
        LinearLayout.LayoutParams safetyLp=new LinearLayout.LayoutParams(-1,-2);safetyLp.topMargin=dp(16);card.addView(safety,safetyLp);
        TextView footer=text("UULink "+BuildConfig.VERSION_NAME+" · 仅控制端",12,MUTED);footer.setGravity(Gravity.CENTER);footer.setPadding(0,dp(22),0,0);card.addView(footer);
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
        LinearLayout bar=new LinearLayout(this);bar.setGravity(Gravity.CENTER_VERTICAL);bar.setPadding(dp(12),dp(4),dp(8),dp(4));bar.setBackgroundColor(Color.WHITE);
        status=text(connectionLabel(origin),14,OriginPolicy.isHttp(origin)?Color.rgb(146,64,14):DARK);
        status.setMaxLines(1);status.setEllipsize(TextUtils.TruncateAt.END);bar.addView(status,new LinearLayout.LayoutParams(0,-2,1));
        Button reload=button("刷新",false);LinearLayout.LayoutParams reloadLp=new LinearLayout.LayoutParams(-2,dp(48));reloadLp.leftMargin=dp(6);bar.addView(reload,reloadLp);
        Button stop=button("退出连接",false);LinearLayout.LayoutParams stopLp=new LinearLayout.LayoutParams(-2,dp(48));stopLp.leftMargin=dp(6);bar.addView(stop,stopLp);root.addView(bar,new LinearLayout.LayoutParams(-1,dp(56)));
        View divider=new View(this);divider.setBackgroundColor(BORDER);root.addView(divider,new LinearLayout.LayoutParams(-1,dp(1)));
        web=new WebView(this);web.setBackgroundColor(BG);root.addView(web,new LinearLayout.LayoutParams(-1,0,1));
        WebSettings s=web.getSettings();s.setUserAgentString(s.getUserAgentString()+" UULinkAndroidController/"+BuildConfig.VERSION_NAME);s.setJavaScriptEnabled(true);s.setDomStorageEnabled(true);s.setAllowFileAccess(false);s.setAllowContentAccess(false);s.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);s.setGeolocationEnabled(false);s.setSafeBrowsingEnabled(true);s.setSupportMultipleWindows(false);s.setJavaScriptCanOpenWindowsAutomatically(false);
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
