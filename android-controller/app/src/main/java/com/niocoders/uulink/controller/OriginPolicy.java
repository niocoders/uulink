package com.niocoders.uulink.controller;
import java.net.URI;
import java.util.Locale;

/** Pure policy: explicit HTTPS origin, no credentials, path, fragment or query. */
final class OriginPolicy {
    static URI validateOrigin(String raw) throws Exception {
        URI p=new URI(raw);
        if(!"https".equalsIgnoreCase(p.getScheme())||p.getHost()==null||p.getUserInfo()!=null||
            p.getRawQuery()!=null||p.getFragment()!=null||
            (p.getRawPath()!=null&&!p.getRawPath().isEmpty()&&!"/".equals(p.getRawPath())))
            throw new IllegalArgumentException("Not a trusted HTTPS origin");
        int port=p.getPort();
        if(port==0||port>65535)throw new IllegalArgumentException("Invalid port");
        return new URI("https",null,p.getHost().toLowerCase(Locale.ROOT),port==443?-1:port,"/",null,null);
    }
    static boolean sameOrigin(URI approved,String raw){
        if(approved==null)return false;
        try{
            URI p=new URI(raw);
            if(!"https".equalsIgnoreCase(p.getScheme())||p.getHost()==null||p.getUserInfo()!=null)return false;
            int ap=approved.getPort()<0?443:approved.getPort();
            int bp=p.getPort()<0?443:p.getPort();
            return approved.getHost().equalsIgnoreCase(p.getHost())&&ap==bp;
        }catch(Exception e){return false;}
    }
}
