package com.niocoders.uulink.controller;
import java.net.URI;
import java.util.Locale;

/** HTTP is supported with separate local user confirmation; origins never silently downgrade. */
final class OriginPolicy {
    static URI validateOrigin(String raw) throws Exception {
        URI p=new URI(raw);
        String scheme=p.getScheme()==null?"":p.getScheme().toLowerCase(Locale.ROOT);
        if(!("https".equals(scheme)||"http".equals(scheme))||p.getHost()==null||p.getUserInfo()!=null||
            p.getRawQuery()!=null||p.getFragment()!=null||
            (p.getRawPath()!=null&&!p.getRawPath().isEmpty()&&!"/".equals(p.getRawPath())))
            throw new IllegalArgumentException("Invalid HTTP(S) origin");
        int port=p.getPort(),defaultPort="https".equals(scheme)?443:80;
        if(port==0||port>65535)throw new IllegalArgumentException("Invalid port");
        return new URI(scheme,null,p.getHost().toLowerCase(Locale.ROOT),port==defaultPort?-1:port,"/",null,null);
    }
    static boolean isHttp(URI origin){return origin!=null&&"http".equalsIgnoreCase(origin.getScheme());}
    static boolean sameOrigin(URI approved,String raw){
        if(approved==null)return false;
        try{
            URI p=new URI(raw);
            if(!approved.getScheme().equalsIgnoreCase(p.getScheme())||p.getHost()==null||p.getUserInfo()!=null)return false;
            int defaultPort=isHttp(approved)?80:443;
            int ap=approved.getPort()<0?defaultPort:approved.getPort();
            int bp=p.getPort()<0?defaultPort:p.getPort();
            return approved.getHost().equalsIgnoreCase(p.getHost())&&ap==bp;
        }catch(Exception e){return false;}
    }
}
