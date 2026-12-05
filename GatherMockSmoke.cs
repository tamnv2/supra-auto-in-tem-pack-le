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
        protected override async Task<HttpResponseMessage> SendAsync(HttpRequestMessage req,CancellationToken ct)
        {
            var action=req.RequestUri!.AbsolutePath.Trim('/');
            Calls.Add(action);
            var text=req.Content==null?"":await req.Content.ReadAsStringAsync(ct);
            string reply=action switch
            {
                "login"=>scenario=="bad-login"?"{\"error\":\"bad\"}":"{\"token\":\"fake-token\"}",
                "auth"=>scenario=="wrong-site"?"{\"status\":true,\"site\":\"wrong\"}":"{\"status\":true,\"site\":\"a\"}",
                "pending"=>scenario=="other-job"?"{\"status\":true,\"pending\":true,\"match\":false}":
                    scenario=="missing-pending"?"{\"status\":true}":"{\"status\":true,\"pending\":false}",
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
            if(Scans==1)
            {
                if(e.GetProperty("code").GetString()!="ORDER123"||e.GetProperty("order").ValueKind!=JsonValueKind.Null)
                    throw new Exception("MOCK_SCAN_WRONG_ORDER");
                return scenario=="wrong-order"?"{\"status\":true,\"order\":\"OTHER\",\"point\":\"P\",\"job\":\"J\",\"pick\":\"L\"}":
                    "{\"status\":true,\"data\":{\"order\":\"ORDER123\",\"point\":\"P\",\"job\":\"J\",\"pick\":\"L\"}}";
            }
            if(Scans!=2||e.GetProperty("code").GetString()!="P"||e.GetProperty("order").GetString()!="ORDER123"||
                e.GetProperty("job").GetString()!="J"||e.GetProperty("pick").GetString()!="L")
                throw new Exception("MOCK_COMMIT_WRONG_PAYLOAD");
            return scenario=="commit-fail"?"{\"status\":true,\"data\":{\"status\":false}}":"{\"status\":true}";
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
        var p=new GatherProfile("https://example.invalid/",[new("ORDER","HY1","https://example.invalid/",["a"])],
            new(){{"login","login"},{"auth","auth"},{"pending","pending"},{"load","load"},{"scan","scan"},{"logout","logout"}},
            new(){{"data","data"},{"status","status"},{"error","error"},{"messages","messages"},{"token","token"},{"site","site"},{"pending","pending"},{"match","match"},{"jobType","type"},{"code","code"},{"order","order"},{"point","point"},{"job","job"},{"pick","pick"}},
            new(){{"user","{user}"},{"password","{password}"},{"client","{secret}"},{"device","{device}"}},"example",[]);
        foreach(var scenario in new[]{"bad-login","wrong-site","other-job","missing-pending","wrong-order","commit-fail","success"})
        {
            using var fake=new Fake(scenario);
            using var http=new HttpClient(fake);
            var client=new GatherClient(mockRoot,http,p);
            client.Confirm("ORDER123");
            var ok=false;
            try{await client.RunAsync("ORDER123",CancellationToken.None);ok=true;}
            catch(GatherFailure){}
            if(ok!=(scenario=="success"))throw new Exception("GATHER_MOCK_OUTCOME_"+scenario);
            var expected=scenario is "success" or "commit-fail"?2:scenario=="wrong-order"?1:0;
            if(fake.Scans!=expected)throw new Exception("GATHER_MOCK_SCAN_COUNT_"+scenario);
            if(client.Pending("ORDER123")!=(expected==2))throw new Exception("GATHER_MOCK_PENDING_"+scenario);
            if(scenario!="bad-login" && fake.Calls.LastOrDefault()!="logout")throw new Exception("GATHER_MOCK_LOGOUT_"+scenario);
            if(expected==2)
            {
                int count=fake.Calls.Count;
                try{await client.RunAsync("ORDER123",CancellationToken.None);throw new Exception("GATHER_MOCK_DUPLICATE_ALLOWED");}
                catch(GatherFailure){}
                if(fake.Calls.Count!=count)throw new Exception("GATHER_MOCK_DUPLICATE_NETWORK");
            }
        }
    }
}
