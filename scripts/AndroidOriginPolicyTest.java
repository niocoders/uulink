package com.niocoders.uulink.controller;
import java.net.URI;
public final class AndroidOriginPolicyTest {
    public static void main(String[] args)throws Exception{
        URI approved=OriginPolicy.validateOrigin("HTTPS://Desk.Example.com:443/");
        if(!approved.toString().equals("https://desk.example.com/"))throw new AssertionError(approved);
        for(String url:new String[]{"https://desk.example.com/settings","https://desk.example.com:443/#route"})
            if(!OriginPolicy.sameOrigin(approved,url))throw new AssertionError(url);
        for(String url:new String[]{"http://desk.example.com/","https://desk.example.com.attacker.example/","https://desk.example.com:444/","https://user@desk.example.com/","file:///tmp/foo"})
            if(OriginPolicy.sameOrigin(approved,url))throw new AssertionError(url);
        URI plaintext=OriginPolicy.validateOrigin("http://Desk.Example.com:80/");
        if(!plaintext.toString().equals("http://desk.example.com/")||!OriginPolicy.isHttp(plaintext)||OriginPolicy.isHttp(approved))throw new AssertionError(plaintext);
        if(!OriginPolicy.sameOrigin(plaintext,"http://desk.example.com:80/login")||OriginPolicy.sameOrigin(plaintext,"https://desk.example.com/")||OriginPolicy.sameOrigin(plaintext,"http://desk.example.com:81/"))throw new AssertionError("plaintext origin mismatch");
        if(!OriginPolicy.validateOrigin("http://192.168.1.2:9527").toString().equals("http://192.168.1.2:9527/"))throw new AssertionError("LAN origin");
        for(String url:new String[]{"ftp://desk.example.com","http://user:pass@desk.example.com","https://desk.example.com/settings","https://desk.example.com/%2F","https://desk.example.com/?x=1","https://desk.example.com/#x","https://desk.example.com:0","https://desk.example.com:65536"}){
            boolean rejected=false;try{OriginPolicy.validateOrigin(url);}catch(Exception expected){rejected=true;}
            if(!rejected)throw new AssertionError("accepted "+url);
        }
        if(OriginPolicy.sameOrigin(null,"https://desk.example.com"))throw new AssertionError("uninitialized origin");
        System.out.println("Android HTTP(S) exact origin policy passed");
    }
}
