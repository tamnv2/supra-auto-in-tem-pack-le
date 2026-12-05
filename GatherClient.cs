using System.Net;
using System.Net.Http.Headers;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;

namespace SupraAutoPackLe;

// A separately provisioned deployment profile provides the service contract.
internal sealed record GatherRoute(string Prefix,string Slot,string Root,string[] Aliases);
internal sealed record GatherProfile(string Auth,GatherRoute[] Routes,Dictionary<string,string> Paths,
    Dictionary<string,string> Fields,Dictionary<string,string> Form,string JobValue,string[] KnownErrors);
internal sealed class GatherFailure(string message) : Exception(message);
internal sealed class GatherSessionRejected(string message) : Exception(message);
internal sealed class GatherClient
{
    private const string ProfileHash="307990efcbfb9912023661b2c7041770ca4db69fcdf85983730a8013c3497f2a";
    private static readonly HttpClient Http=new(new HttpClientHandler{AllowAutoRedirect=false,UseCookies=false})
        {Timeout=TimeSpan.FromSeconds(60)};
    private static readonly SemaphoreSlim Gate=new(1,1);
    private const string DefaultSlot="HY1";
    private readonly string _root;
    private readonly HttpClient _http;
    private readonly GatherProfile? _testProfile;
    public GatherClient(string root){_root=root;_http=Http;}
    internal GatherClient(string root,HttpClient testTransport,GatherProfile testProfile)
    {_root=root;_http=testTransport;_testProfile=testProfile;}
    private GatherProfile Profile()
    {
        if(_testProfile!=null)return _testProfile;
        var path=Path.Combine(AppContext.BaseDirectory,"gather-profile.json");
        if(!File.Exists(path))throw new GatherFailure("Chưa cài cấu hình tập kết nội bộ.");
        var bytes=File.ReadAllBytes(path);
        if(!string.Equals(Convert.ToHexString(SHA256.HashData(bytes)),ProfileHash,StringComparison.OrdinalIgnoreCase))
            throw new GatherFailure("Cấu hình tập kết không đúng phiên bản.");
        return JsonSerializer.Deserialize<GatherProfile>(bytes,new JsonSerializerOptions{PropertyNameCaseInsensitive=true})
            ??throw new GatherFailure("Cấu hình tập kết không hợp lệ.");
    }
    private string Marker(string so)=>Path.Combine(_root,"gather-pending-"+Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(so)))+".lock");
    public bool Pending(string so)=>File.Exists(Marker(so));
    public void Confirm(string so)=>File.Delete(Marker(so));
    public static bool IsActivated(string root)
    {
        try
        {
            var bytes=ProtectedData.Unprotect(File.ReadAllBytes(Path.Combine(root,"gather-activation.dpapi")),null,DataProtectionScope.CurrentUser);
            try{return bytes.AsSpan().SequenceEqual(new byte[]{71,65,49});}
            finally{CryptographicOperations.ZeroMemory(bytes);}
        }
        catch{return false;}
    }
    public static bool Activate(string root,string password)
    {
        var digest=Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(password)));
        if(!string.Equals(digest,"9b9fb055309372a35af53b53b52397df1538329bc71442a5d3acda49185a6fba",StringComparison.OrdinalIgnoreCase))return false;
        File.WriteAllBytes(Path.Combine(root,"gather-activation.dpapi"),ProtectedData.Protect(new byte[]{71,65,49},null,DataProtectionScope.CurrentUser));
        return true;
    }
    private static JsonElement? Find(JsonElement e,string key)
    {
        if(e.ValueKind!=JsonValueKind.Object)return null;
        JsonElement? found=null;
        foreach(var item in e.EnumerateObject())
        {
            if(!string.Equals(item.Name,key,StringComparison.OrdinalIgnoreCase))continue;
            if(found.HasValue)throw new GatherFailure("Phản hồi tập kết trùng trường.");
            found=item.Value;
        }
        return found;
    }
    private static IEnumerable<JsonElement> Parts(GatherProfile p,JsonElement e)
    {
        if(e.ValueKind!=JsonValueKind.Object)throw new GatherFailure("Phản hồi tập kết không hợp lệ.");
        yield return e;
        var nested=Find(e,p.Fields["data"]);
        if(nested.HasValue && nested.Value.ValueKind==JsonValueKind.Object)yield return nested.Value;
    }
    private static string? Field(GatherProfile p,JsonElement e,string key)
    {
        string? result=null;
        foreach(var part in Parts(p,e))
        {
            var v=Find(part,p.Fields[key]);
            if(!v.HasValue || v.Value.ValueKind==JsonValueKind.Null)continue;
            var val=v.Value.ToString().Trim();
            if(result!=null && !string.Equals(result,val,StringComparison.Ordinal))
                throw new GatherFailure("Phản hồi tập kết mâu thuẫn.");
            result=val;
        }
        return result;
    }
    private static bool Empty(JsonElement v)=>v.ValueKind==JsonValueKind.Null ||
        (v.ValueKind==JsonValueKind.String && string.IsNullOrWhiteSpace(v.GetString())) ||
        (v.ValueKind==JsonValueKind.Array && v.GetArrayLength()==0);
    internal static void RequireSuccess(GatherProfile p,JsonElement e)
        =>CheckResponse(p,e,true);
    private static void CheckResponse(GatherProfile p,JsonElement e,bool requireStatus)
    {
        bool ok=false;
        foreach(var part in Parts(p,e))
        {
            foreach(var key in new[]{"error","messages"})
            {
                var err=Find(part,p.Fields[key]);
                if(err.HasValue && !Empty(err.Value))
                {
                    var code=Find(part,p.Fields["error"])?.ToString();
                    var safe=p.KnownErrors.FirstOrDefault(x=>x==code);
                    throw new GatherFailure("WMS từ chối tác vụ tập kết"+(safe==null?".":" ("+safe+")."));
                }
            }
            var s=Find(part,p.Fields["status"]);
            if(!s.HasValue || s.Value.ValueKind==JsonValueKind.Null ||
                (s.Value.ValueKind==JsonValueKind.String && string.IsNullOrWhiteSpace(s.Value.GetString())))continue;
            if(s.Value.ToString().Trim().ToUpperInvariant() is "TRUE" or "SUCCESS" or "SUCCEEDED" or "OK")ok=true;
            else throw new GatherFailure("WMS chưa xác nhận thành công.");
        }
        if(requireStatus&&!ok)throw new GatherFailure("WMS thiếu xác nhận thành công.");
    }
    private async Task<JsonElement> Send(GatherProfile p,string root,string action,string? token,
        HttpContent? body,CancellationToken ct,bool login=false,bool logout=false)
    {
        var uri=new Uri(new Uri(root),p.Paths[action]);
        if(uri.Scheme!="https" || uri.Host!=new Uri(root).Host)throw new GatherFailure("Địa chỉ kết nối không hợp lệ.");
        using var req=new HttpRequestMessage(HttpMethod.Post,uri){Content=body};
        req.Headers.Accept.ParseAdd("application/json");
        req.Headers.UserAgent.ParseAdd("WmsPackingAssistant/1.8.20");
        if(token!=null)req.Headers.Authorization=new AuthenticationHeaderValue("Bearer",token);
        using var timeout=CancellationTokenSource.CreateLinkedTokenSource(ct);
        timeout.CancelAfter(TimeSpan.FromSeconds(60));
        using var res=await _http.SendAsync(req,HttpCompletionOption.ResponseHeadersRead,timeout.Token);
        if(logout && res.StatusCode==HttpStatusCode.Unauthorized)return default;
        if(token!=null && res.StatusCode==HttpStatusCode.Unauthorized)
            throw new GatherSessionRejected("Phiên tập kết đã hết hiệu lực hoặc bị thu hồi. Đăng nhập lại chủ động tại tab Tài khoản tập kết.");
        if(res.StatusCode==HttpStatusCode.Forbidden)
            throw new GatherFailure("WMS từ chối quyền truy cập. Không tự đăng nhập lại.");
        if(!res.IsSuccessStatusCode)throw new GatherFailure(login?"Không thể đăng nhập tài khoản tập kết.":"WMS trả lỗi kết nối hoặc từ chối tác vụ.");
        using var stream=await res.Content.ReadAsStreamAsync(timeout.Token);
        using var ms=new MemoryStream();
        byte[] buffer=new byte[8192];
        while(true){var n=await stream.ReadAsync(buffer.AsMemory(),timeout.Token);if(n==0)break;if(ms.Length+n>1048576)throw new GatherFailure("Phản hồi WMS quá lớn.");ms.Write(buffer,0,n);}
        if(logout && ms.Length==0)return default;
        using var doc=JsonDocument.Parse(ms.ToArray());
        return doc.RootElement.Clone();
    }
    private static HttpContent Json(Dictionary<string,object?> body)=>new StringContent(JsonSerializer.Serialize(body),Encoding.UTF8,"application/json");
    private static HttpContent Blank()=>new StringContent("",Encoding.UTF8,"application/json");
    private static GatherRoute FixedRoute(GatherProfile p)
        =>p.Routes.SingleOrDefault(x=>x.Slot==DefaultSlot)
            ??throw new GatherFailure("Chưa có cấu hình kho HY1.");
    private static bool CheckSite(GatherProfile p,GatherRoute route,JsonElement response)
    {
        bool found=false;
        foreach(var part in Parts(p,response))
        {
            var value=Find(part,p.Fields["site"]);
            if(!value.HasValue || value.Value.ValueKind==JsonValueKind.Null)continue;
            if(value.Value.ValueKind!=JsonValueKind.String)
                throw new GatherFailure("WMS trả thông tin kho không hợp lệ.");
            var site=value.Value.GetString()?.Trim();
            if(string.IsNullOrWhiteSpace(site))continue;
            if(!route.Aliases.Contains(site,StringComparer.OrdinalIgnoreCase))
                throw new GatherFailure("WMS xác nhận tài khoản thuộc kho khác HY1.");
            found=true;
        }
        return found;
    }
    private async Task<bool> ReadPending(GatherProfile p,GatherRoute r,string token,CancellationToken ct)
    {
        var job=new Dictionary<string,object?>{{p.Fields["jobType"],p.JobValue}};
        var pending=await Send(p,r.Root,"pending",token,Json(job),ct);
        CheckResponse(p,pending,false);
        CheckSite(p,r,pending);
        if(!bool.TryParse(Field(p,pending,"pending"),out bool hasJob))
            throw new GatherFailure("WMS chưa xác nhận được Job tại HY1.");
        if(hasJob && !string.Equals(Field(p,pending,"match"),"true",StringComparison.OrdinalIgnoreCase))
            throw new GatherFailure("Tài khoản đang thực hiện Job khác.");
        return hasJob;
    }
    private GatherSessionStore Sessions=>new(_root);
    private FileStream LockOperation()
    {
        try{return new FileStream(Path.Combine(_root,"gather-operation.lock"),FileMode.OpenOrCreate,FileAccess.ReadWrite,FileShare.None);}
        catch(IOException){throw new GatherFailure("Một cửa sổ khác đang thực hiện tập kết.");}
    }
    public string SessionStatus()
    {
        try
        {
            var state=Sessions.Load();
            return state.Paused?"Đã dừng phiên · Bấm Đăng nhập để sử dụng":
                state.Token!=null?"Có phiên HY1 đã lưu · Kiểm tra khi WMS yêu cầu":
                "Chưa có phiên tập kết HY1";
        }
        catch{return "Không đọc được phiên đã lưu";}
    }
    public void ChangeSettings(Action change)
    {
        if(!Gate.Wait(0))throw new GatherFailure("Đang xử lý tập kết. Chưa thể thay đổi tài khoản.");
        try
        {
            using var file=LockOperation();
            if(Sessions.Load().Token!=null)
                throw new GatherFailure("Đang lưu phiên HY1. Hãy chủ động Đăng xuất trước khi thay đổi tài khoản hoặc key.");
            change();
        }
        finally{Gate.Release();}
    }
    public async Task<bool> StartAsync(CancellationToken ct)
    {
        if(!IsActivated(_root)||new GatherAccountStore(_root,DefaultSlot).Load()==null||
            new GatherAccountStore(_root,"CLIENT").Load()==null)return false;
        if(Sessions.Load().Paused)return false;
        await WithSession(DefaultSlot,(_,_,_,_)=>Task.CompletedTask,ct,verifyExisting:true);
        return true;
    }
    public async Task LogoutAsync(CancellationToken ct)
    {
        await Gate.WaitAsync(ct);
        try
        {
            using var file=LockOperation();
            var state=Sessions.Load();
            if(state.Token!=null)
            {
                var p=Profile();
                var reply=await Send(p,p.Auth,"logout",state.Token,Blank(),ct,logout:true);
                if(reply.ValueKind!=JsonValueKind.Undefined)CheckResponse(p,reply,false);
            }
            Sessions.Save(new(null,null,true));
        }
        catch(HttpRequestException){throw new GatherFailure("Không kết nối được WMS để đăng xuất. Phiên chưa được xóa.");}
        catch(JsonException){throw new GatherFailure("Không xác minh được phản hồi đăng xuất. Phiên chưa được xóa.");}
        finally{Gate.Release();}
    }
    private async Task WithSession(string slot,Func<GatherProfile,GatherRoute,string,bool?,Task> action,CancellationToken ct,
        bool explicitLogin=false,bool verifyExisting=false)
    {
        if(slot!=DefaultSlot)throw new GatherFailure("Phần mềm chỉ hỗ trợ tập kết HY1.");
        if(!IsActivated(_root))throw new GatherFailure("Chưa kích hoạt chức năng tập kết tại tab Tài khoản tập kết.");
        await Gate.WaitAsync(ct);
        FileStream? localLock=null;
        string phase="Chuẩn bị đăng nhập";
        bool newLogin=false;
        GatherSession? verifying=null;
        try
        {
            localLock=LockOperation();
            var p=Profile();
            var route=FixedRoute(p);
            var account=new GatherAccountStore(_root,slot).Load()??throw new GatherFailure("Chưa lưu tài khoản tập kết "+slot+".");
            var config=new GatherAccountStore(_root,"CLIENT").Load()??throw new GatherFailure("Chưa có cấu hình xác thực WMS được cấp phép.");
            var state=Sessions.Load();
            if(state.Paused&&!explicitLogin)
                throw new GatherFailure("Phiên tập kết đã dừng. Bấm Đăng nhập tại tab Tài khoản tập kết.");
            var binding=GatherSessionStore.Bind(account,config);
            if(state.Token!=null && state.Binding!=binding)
                throw new GatherFailure("Cấu hình khác với phiên đã lưu. Hãy đăng xuất chủ động trước khi đăng nhập.");
            string? token=state.Token;
            bool? pending=null;
            if(token==null)
            {
                newLogin=true;
                var form=p.Form.ToDictionary(x=>x.Key,x=>x.Value switch
                {"{user}"=>account.Username,"{password}"=>account.Password,"{device}"=>config.Username,"{secret}"=>config.Password,_=>x.Value});
                phase="Đăng nhập lấy phiên";
                var login=await Send(p,p.Auth,"login",null,new FormUrlEncodedContent(form),ct,true);
                CheckResponse(p,login,false);
                token=Field(p,login,"token");
                if(string.IsNullOrWhiteSpace(token))throw new GatherFailure("Không thể đăng nhập tài khoản tập kết "+slot+".");
                // Retain the obtained token only in a paused state until identity
                // and warehouse access are checked. No automatic logout on failure.
                verifying=new(token,binding,true);
                Sessions.Save(verifying);
                phase="Xác thực tài khoản và kho";
                var authenticated=await Send(p,p.Auth,"auth",token,Blank(),ct);
                CheckResponse(p,authenticated,false);
                bool siteKnown=CheckSite(p,route,authenticated);
                siteKnown=CheckSite(p,route,login)||siteKnown;
                if(!siteKnown)
                {
                    phase="Kiểm tra quyền truy cập kho";
                    pending=await ReadPending(p,route,token,ct);
                }
                Sessions.Save(new(token,binding,false));
                verifying=null;
                newLogin=false;
            }
            else if(verifyExisting)
            {
                verifying=state with{Paused=true};
                Sessions.Save(verifying);
                phase="Xác thực tài khoản và kho";
                var authenticated=await Send(p,p.Auth,"auth",token,Blank(),ct);
                CheckResponse(p,authenticated,false);
                if(!CheckSite(p,route,authenticated))
                {
                    phase="Kiểm tra quyền truy cập kho";
                    pending=await ReadPending(p,route,token,ct);
                }
                Sessions.Save(state with{Paused=false});
                verifying=null;
            }
            phase="Tập kết";
            await action(p,route,token,pending);
        }
        catch(GatherSessionRejected ex)
        {
            Sessions.Save(new(null,null,true));
            throw new GatherFailure(phase+" "+slot+": "+ex.Message);
        }
        catch(GatherFailure ex)
        {
            if(newLogin&&verifying==null)Sessions.Save(new(null,null,true));
            throw new GatherFailure(phase+" "+slot+": "+ex.Message);
        }
        catch(OperationCanceledException) when(ct.IsCancellationRequested){throw;}
        catch(OperationCanceledException)
        {
            if(newLogin&&verifying==null)Sessions.Save(new(null,null,true));
            throw new GatherFailure(phase+" "+slot+": Hết thời gian chờ WMS.");
        }
        catch(HttpRequestException)
        {
            if(newLogin&&verifying==null)Sessions.Save(new(null,null,true));
            throw new GatherFailure(phase+" "+slot+": Không kết nối được WMS.");
        }
        catch(JsonException)
        {
            if(newLogin&&verifying==null)Sessions.Save(new(null,null,true));
            throw new GatherFailure(phase+" "+slot+": Phản hồi WMS không đúng định dạng.");
        }
        finally
        {
            localLock?.Dispose();
            Gate.Release();
        }
    }
    public Task TestAsync(string slot,CancellationToken ct)=>WithSession(slot,(_,_,_,_)=>Task.CompletedTask,ct,explicitLogin:true,verifyExisting:true);
    public async Task RunAsync(string so,CancellationToken ct)
    {
        if(Pending(so))throw new GatherFailure("SO có kết quả tập kết chưa xác minh. Kiểm tra WMS trước khi xử lý lại.");
        var route=FixedRoute(Profile());
        if(!so.StartsWith(route.Prefix,StringComparison.Ordinal)||so.Length<=route.Prefix.Length)
            throw new GatherFailure("SO không thuộc phạm vi tập kết HY1.");
        await WithSession(DefaultSlot,async(p,r,token,preflight)=>{
            var keys=p.Fields;
            string step="Kiểm tra Job";
            try{
            if(Pending(so))throw new GatherFailure("SO đang chờ xác minh kết quả tập kết.");
            var job=new Dictionary<string,object?>{{keys["jobType"],p.JobValue}};
            bool hasJob=preflight??await ReadPending(p,r,token,ct);
            if(!hasJob){step="Mở Job";RequireSuccess(p,await Send(p,r.Root,"load",token,Json(job),ct));}
            step="Đọc SO và điểm tập kết";
            Dictionary<string,object?> Scan(string code,string? order,string? j,string? pick)=>new()
                {{keys["code"],code},{keys["order"],order},{keys["job"],j},{keys["pick"],pick}};
            var scan=await Send(p,r.Root,"scan",token,Json(Scan(so,null,null,null)),ct);
            // Read-only order resolution requires matching order and complete job/point fields.
            CheckResponse(p,scan,false);
            var order=Field(p,scan,"order");var point=Field(p,scan,"point");var jobId=Field(p,scan,"job");var pickId=Field(p,scan,"pick");
            if(!string.Equals(order,so,StringComparison.OrdinalIgnoreCase)||string.IsNullOrWhiteSpace(point)||
                string.IsNullOrWhiteSpace(jobId)||string.IsNullOrWhiteSpace(pickId))
                throw new GatherFailure("Thông tin SO, Job hoặc điểm tập kết không hợp lệ.");
            ct.ThrowIfCancellationRequested();
            step="Xác nhận điểm tập kết";
            using(var marker=new FileStream(Marker(so),FileMode.CreateNew,FileAccess.Write,FileShare.None)){marker.WriteByte(1);marker.Flush(true);}
            try
            {
                var result=await Send(p,r.Root,"scan",token,Json(Scan(point.ToUpperInvariant(),so,jobId,pickId)),ct);
                RequireSuccess(p,result);
            }
            catch(GatherSessionRejected ex){throw new GatherSessionRejected("Chưa xác minh kết quả tập kết. "+ex.Message+" Kiểm tra WMS, không gửi lại.");}
            catch(GatherFailure ex){throw new GatherFailure("Chưa xác minh kết quả tập kết. "+ex.Message+" Kiểm tra WMS; không tự gửi lại.");}
            catch{throw new GatherFailure("Chưa xác minh kết quả tập kết. Kiểm tra WMS; không tự gửi lại.");}
            }
            catch(GatherSessionRejected ex){throw new GatherSessionRejected(step+": "+ex.Message);}
            catch(GatherFailure ex){throw new GatherFailure(step+": "+ex.Message);}
            catch(OperationCanceledException) when(ct.IsCancellationRequested){throw;}
            catch(OperationCanceledException){throw new GatherFailure(step+": Hết thời gian chờ WMS.");}
            catch(HttpRequestException){throw new GatherFailure(step+": Lỗi kết nối WMS.");}
            catch(JsonException){throw new GatherFailure(step+": Phản hồi WMS không đúng định dạng.");}
        },ct);
    }
}
