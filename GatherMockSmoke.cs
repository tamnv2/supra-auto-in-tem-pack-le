using System.Net;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;

namespace SupraAutoPackLe;

// All paths, field names, orders, credentials and responses here are synthetic.
// No network is used; the production transport is never invoked.
internal static class GatherMockSmoke
{
    private sealed class Fake(string scenario) : HttpMessageHandler
    {
        public readonly List<string> Calls=[];
        public int Scans;
        public bool Revoked;
        public bool RejectLogout;
        public bool RevokeCommit;
        public bool DenyAuth;
        protected override async Task<HttpResponseMessage> SendAsync(HttpRequestMessage req,CancellationToken ct)
        {
            var action=req.RequestUri!.AbsolutePath.Trim('/');
            Calls.Add(action);
            var text=req.Content==null?"":await req.Content.ReadAsStringAsync(ct);
            if(action=="logout" && RejectLogout)return new HttpResponseMessage(HttpStatusCode.ServiceUnavailable);
            if(action!="login" && Revoked)return new HttpResponseMessage(HttpStatusCode.Unauthorized);
            if(action=="auth" && DenyAuth)return new HttpResponseMessage(HttpStatusCode.Forbidden);
            if(action=="scan" && RevokeCommit && Scans%2==1){Scans++;return new HttpResponseMessage(HttpStatusCode.Unauthorized);}
            string reply=action switch
            {
                "login"=>scenario=="bad-login"?"{\"error\":\"bad\"}":"{\"token\":\"fake-token\"}",
                "auth"=>scenario switch
                {
                    "wrong-site"=>"{\"status\":true,\"site\":\"wrong\"}",
                    "auth-flat"=>"{\"site\":\"a\"}",
                    "auth-nested"=>"{\"data\":{\"site\":\"a\"}}",
                    "auth-empty-status"=>"{\"status\":\"\",\"site\":\"a\"}",
                    "auth-missing-site" or "auth-no-site-bad-job" or "auth-no-site-wrong-job-site"=>"{\"status\":true}",
                    "auth-blank-site"=>"{\"site\":\"  \"}",
                    "auth-alias"=>"{\"site\":\"a\",\"data\":{\"site\":\"A2\"}}",
                    "auth-conflicting-site"=>"{\"site\":\"a\",\"data\":{\"site\":\"wrong\"}}",
                    "auth-false"=>"{\"status\":false,\"site\":\"a\"}",
                    "auth-nested-false"=>"{\"status\":true,\"site\":\"a\",\"data\":{\"status\":false}}",
                    "auth-error"=>"{\"site\":\"a\",\"error\":\"bad\"}",
                    _=>"{\"status\":true,\"site\":\"a\"}"
                },
                "pending"=>scenario=="other-job"?"{\"status\":true,\"pending\":true,\"match\":false}":
                    scenario is "missing-pending" or "auth-no-site-bad-job"?"{\"status\":true}":
                    scenario=="auth-no-site-wrong-job-site"?"{\"status\":true,\"pending\":false,\"site\":\"wrong\"}":"{\"status\":true,\"pending\":false}",
                "load"=>"{\"status\":true}",
                "scan"=>Scan(text),
                "logout"=>"{}",
                _=>throw new Exception("MOCK_UNEXPECTED_PATH")
            };
            if(action!="login"&&req.Headers.Authorization?.Parameter!="fake-token")throw new Exception("MOCK_BAD_TOKEN");
            return new HttpResponseMessage(HttpStatusCode.OK){Content=new StringContent(reply,Encoding.UTF8,"application/json")};
        }
        private string Scan(string text)
        {
            Scans++;
            using var doc=JsonDocument.Parse(text);
            var e=doc.RootElement;
            if(Scans%2==1)
            {
                if(e.GetProperty("code").GetString()!="ORDER123"||e.GetProperty("order").ValueKind!=JsonValueKind.Null)
                    throw new Exception("MOCK_SCAN_WRONG_ORDER");
                return scenario=="wrong-order"?"{\"status\":true,\"order\":\"OTHER\",\"point\":\"P\",\"job\":\"J\",\"pick\":\"L\"}":
                    scenario=="scan-flat"?"{\"order\":\"ORDER123\",\"point\":\"P\",\"job\":\"J\",\"pick\":\"L\"}":
                    "{\"status\":true,\"data\":{\"order\":\"ORDER123\",\"point\":\"P\",\"job\":\"J\",\"pick\":\"L\"}}";
            }
            if(e.GetProperty("code").GetString()!="P"||e.GetProperty("order").GetString()!="ORDER123"||
                e.GetProperty("job").GetString()!="J"||e.GetProperty("pick").GetString()!="L")
                throw new Exception("MOCK_COMMIT_WRONG_PAYLOAD");
            return scenario=="commit-fail"?"{\"status\":true,\"data\":{\"status\":false}}":
                scenario=="commit-missing-status"?"{}":"{\"status\":true}";
        }
    }
    public static async Task Run(string root)
    {
        var mockRoot=Path.Combine(root,"mock-gather");
        Directory.CreateDirectory(mockRoot);
        File.WriteAllBytes(Path.Combine(mockRoot,"gather-activation.dpapi"),
            ProtectedData.Protect(new byte[]{71,65,49},null,DataProtectionScope.CurrentUser));
        new GatherAccountStore(mockRoot,"HY1").Save(new("sample","fake"));
        new GatherAccountStore(mockRoot,"CLIENT").Save(new("device","sample-key"));
        var p=new GatherProfile("https://example.invalid/",[new("ORDER","HY1","https://example.invalid/",["a","a2"]),new("OTHER","HY2","https://other.invalid/",["b"])],
            new(){{"login","login"},{"auth","auth"},{"pending","pending"},{"load","load"},{"scan","scan"},{"logout","logout"}},
            new(){{"data","data"},{"status","status"},{"error","error"},{"messages","messages"},{"token","token"},{"site","site"},{"pending","pending"},{"match","match"},{"jobType","type"},{"code","code"},{"order","order"},{"point","point"},{"job","job"},{"pick","pick"}},
            new(){{"user","{user}"},{"password","{password}"},{"client","{secret}"},{"device","{device}"}},"example",[]);
        using(var guardFake=new Fake("success"))
        using(var guardHttp=new HttpClient(guardFake))
        {
            var guard=new GatherClient(mockRoot,guardHttp,p);
            try{await guard.TestAsync("HY2",CancellationToken.None);throw new Exception("GATHER_OTHER_SITE_LOGIN");}
            catch(GatherFailure){}
            try{await guard.RunAsync("OTHER123",CancellationToken.None);throw new Exception("GATHER_OTHER_SITE_ORDER");}
            catch(GatherFailure){}
            if(guardFake.Calls.Count!=0)throw new Exception("GATHER_OTHER_SITE_NETWORK");
        }
        foreach(var scenario in new[]{"bad-login","wrong-site","other-job","missing-pending","wrong-order","commit-fail","commit-missing-status","success","auth-flat","auth-nested","auth-empty-status","auth-missing-site","auth-blank-site","auth-alias","auth-conflicting-site","auth-no-site-bad-job","auth-no-site-wrong-job-site","auth-false","auth-nested-false","auth-error","scan-flat"})
        {
            var isolated=Path.Combine(mockRoot,scenario);
            Directory.CreateDirectory(isolated);
            File.Copy(Path.Combine(mockRoot,"gather-activation.dpapi"),Path.Combine(isolated,"gather-activation.dpapi"));
            new GatherAccountStore(isolated,"HY1").Save(new("sample","fake"));
            new GatherAccountStore(isolated,"CLIENT").Save(new("device","sample-key"));
            using var fake=new Fake(scenario);
            using var http=new HttpClient(fake);
            var client=new GatherClient(isolated,http,p);
            client.Confirm("ORDER123");
            if(scenario.StartsWith("auth-",StringComparison.Ordinal))
            {
                bool authOk=false;
                try{await client.TestAsync("HY1",CancellationToken.None);authOk=true;}catch(GatherFailure ex)
                {if(!ex.Message.Contains("Xác thực tài khoản và kho")&&!ex.Message.Contains("Kiểm tra quyền truy cập kho"))throw;}
                if(authOk!=(scenario is "auth-flat" or "auth-nested" or "auth-empty-status" or "auth-missing-site" or "auth-blank-site" or "auth-alias") || fake.Scans!=0)
                    throw new Exception("GATHER_AUTH_TEST_"+scenario);
                if(fake.Calls.Contains("load")||fake.Calls.Contains("scan"))throw new Exception("GATHER_AUTH_MUTATED_JOB");
                if((scenario is "auth-missing-site" or "auth-blank-site") && fake.Calls.Count(x=>x=="pending")!=1)
                    throw new Exception("GATHER_AUTH_SITE_PREFLIGHT");
                fake.Calls.Clear();
            }
            var ok=false;
            try{await client.RunAsync("ORDER123",CancellationToken.None);ok=true;}
            catch(GatherFailure){}
            var shouldSucceed=scenario is "success" or "auth-flat" or "auth-nested" or "auth-empty-status" or "auth-missing-site" or "auth-blank-site" or "auth-alias" or "scan-flat";
            if(ok!=shouldSucceed)throw new Exception("GATHER_MOCK_OUTCOME_"+scenario);
            var expected=shouldSucceed || scenario is "commit-fail" or "commit-missing-status"?2:scenario=="wrong-order"?1:0;
            if(fake.Scans!=expected)throw new Exception("GATHER_MOCK_SCAN_COUNT_"+scenario);
            if(shouldSucceed && fake.Calls.Count(x=>x=="pending")!=1)throw new Exception("GATHER_DUPLICATE_PENDING");
            if((scenario is "wrong-site" or "auth-conflicting-site" or "auth-false" or "auth-nested-false" or "auth-error") && fake.Calls.Contains("pending"))
                throw new Exception("GATHER_INVALID_IDENTITY_PREFLIGHT");
            if(client.Pending("ORDER123")!=(expected==2))throw new Exception("GATHER_MOCK_PENDING_"+scenario);
            if(fake.Calls.Contains("logout"))throw new Exception("GATHER_UNREQUESTED_LOGOUT_"+scenario);
            if(expected==2)
            {
                int count=fake.Calls.Count;
                try{await client.RunAsync("ORDER123",CancellationToken.None);throw new Exception("GATHER_MOCK_DUPLICATE_ALLOWED");}
                catch(GatherFailure){}
                if(fake.Calls.Count!=count)throw new Exception("GATHER_MOCK_DUPLICATE_NETWORK");
            }
        }
        // Restart, repeated orders, explicit logout, server revocation and ambiguous writes.
        using var lifecycleFake=new Fake("success");
        using var lifecycleHttp=new HttpClient(lifecycleFake);
        var active=new GatherClient(mockRoot,lifecycleHttp,p);
        if(!await active.StartAsync(CancellationToken.None))throw new Exception("GATHER_START_LOGIN");
        if(lifecycleFake.Calls.Count(x=>x=="login")!=1||lifecycleFake.Calls.Count(x=>x=="auth")!=1)
            throw new Exception("GATHER_START_CALLS");
        if(Encoding.UTF8.GetString(File.ReadAllBytes(Path.Combine(mockRoot,"gather-session.dpapi"))).Contains("fake-token",StringComparison.Ordinal))
            throw new Exception("GATHER_SESSION_PLAINTEXT");
        for(int i=0;i<3;i++)
        {
            await new GatherClient(mockRoot,lifecycleHttp,p).RunAsync("ORDER123",CancellationToken.None);
            active.Confirm("ORDER123");
        }
        if(lifecycleFake.Calls.Count(x=>x=="login")!=1||lifecycleFake.Calls.Count(x=>x=="auth")!=1||lifecycleFake.Calls.Contains("logout"))
            throw new Exception("GATHER_SESSION_NOT_REUSED");
        var reopened=new GatherClient(mockRoot,lifecycleHttp,p);
        if(!await reopened.StartAsync(CancellationToken.None)||lifecycleFake.Calls.Count(x=>x=="login")!=1||
           lifecycleFake.Calls.Count(x=>x=="auth")!=2)throw new Exception("GATHER_RESTART_SESSION");
        lifecycleFake.DenyAuth=true;
        try{await reopened.StartAsync(CancellationToken.None);throw new Exception("GATHER_RESTART_DENIAL_IGNORED");}
        catch(GatherFailure){}
        var deniedState=new GatherSessionStore(mockRoot).Load();
        if(!deniedState.Paused||deniedState.Token==null)throw new Exception("GATHER_DENIED_STATE");
        int deniedCalls=lifecycleFake.Calls.Count;
        try{await reopened.RunAsync("ORDER123",CancellationToken.None);throw new Exception("GATHER_DENIED_SCAN");}
        catch(GatherFailure){}
        if(lifecycleFake.Calls.Count!=deniedCalls)throw new Exception("GATHER_DENIED_NETWORK");
        lifecycleFake.DenyAuth=false;
        await reopened.TestAsync("HY1",CancellationToken.None);
        if(new GatherSessionStore(mockRoot).Load().Paused||lifecycleFake.Calls.Count(x=>x=="login")!=1)
            throw new Exception("GATHER_RESUME_VALID_TOKEN");
        try{reopened.ChangeSettings(()=>throw new Exception("GATHER_SETTINGS_WHILE_ACTIVE"));throw new Exception("GATHER_SETTINGS_UNLOCKED");}
        catch(GatherFailure){}
        lifecycleFake.RejectLogout=true;
        try{await reopened.LogoutAsync(CancellationToken.None);throw new Exception("GATHER_LOGOUT_FALSE_SUCCESS");}
        catch(GatherFailure){}
        if(new GatherSessionStore(mockRoot).Load().Token==null)throw new Exception("GATHER_LOGOUT_LOST_TOKEN");
        lifecycleFake.RejectLogout=false;
        await reopened.LogoutAsync(CancellationToken.None);
        int stoppedCalls=lifecycleFake.Calls.Count;
        if(await new GatherClient(mockRoot,lifecycleHttp,p).StartAsync(CancellationToken.None))
            throw new Exception("GATHER_LOGOUT_RESTARTED");
        try{await reopened.RunAsync("ORDER123",CancellationToken.None);throw new Exception("GATHER_LOGOUT_SCAN_RESTARTED");}
        catch(GatherFailure){}
        if(lifecycleFake.Calls.Count!=stoppedCalls)throw new Exception("GATHER_LOGOUT_NETWORK");
        await reopened.TestAsync("HY1",CancellationToken.None);
        if(lifecycleFake.Calls.Count(x=>x=="login")!=2)throw new Exception("GATHER_MANUAL_LOGIN");
        lifecycleFake.Revoked=true;
        int before=lifecycleFake.Calls.Count;
        try{await reopened.RunAsync("ORDER123",CancellationToken.None);throw new Exception("GATHER_REVOKED_ALLOWED");}
        catch(GatherFailure){}
        if(lifecycleFake.Calls.Count!=before+1||!new GatherSessionStore(mockRoot).Load().Paused)
            throw new Exception("GATHER_REVOCATION_RETRY");
        lifecycleFake.Revoked=false;
        if(await reopened.StartAsync(CancellationToken.None))throw new Exception("GATHER_REVOCATION_RESTART");
        await reopened.TestAsync("HY1",CancellationToken.None);
        lifecycleFake.RevokeCommit=true;
        try{await reopened.RunAsync("ORDER123",CancellationToken.None);throw new Exception("GATHER_COMMIT_REVOKED_ALLOWED");}
        catch(GatherFailure){}
        if(!reopened.Pending("ORDER123")||!new GatherSessionStore(mockRoot).Load().Paused)
            throw new Exception("GATHER_COMMIT_REVOKED_MARKER");
        before=lifecycleFake.Calls.Count;
        try{await reopened.RunAsync("ORDER123",CancellationToken.None);throw new Exception("GATHER_COMMIT_REPLAY");}
        catch(GatherFailure){}
        if(lifecycleFake.Calls.Count!=before)throw new Exception("GATHER_COMMIT_REPLAY_NETWORK");
    }
}
