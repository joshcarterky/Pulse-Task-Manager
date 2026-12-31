#requires -Version 7.4
$ErrorActionPreference='Stop'
. "$PSScriptRoot/Security.ps1"
function Assert-Blocked([scriptblock]$Action){
 try{& $Action}catch{return}
 throw "Security gate accepted invalid input $Action"
}
$q=@(@{package=@{name='fixture'};version='1'})
Assert-PulseAdvisories @{results=@(@{})} $q
Assert-Blocked {Assert-PulseAdvisories @{results=@()} $q}
Assert-Blocked {Assert-PulseAdvisories @{results=@(@{vulns=@(@{id='fixture'})})} $q}
Assert-Blocked {Assert-PulseAdvisories @{results=@(@{next_page_token='more'})} $q}
Assert-Blocked {Assert-PulseAdvisories @{results=@(@{error='failed'})} $q}
Assert-Blocked {Assert-PulseAdvisories @{results=@($null)} $q}
$pr=@{merged_at='2026-01-02';merge_commit_sha='abc';head=@{sha='123'};base=@{ref='main'};user=@{login='author'}}
$approval=@{user=@{login='reviewer';type='User'};state='APPROVED';commit_id='123';author_association='COLLABORATOR';submitted_at='2026-01-01'}
Assert-PulseReview $pr @($approval) 'abc'
Assert-Blocked {Assert-PulseReview $pr @() 'abc'}
Assert-Blocked {Assert-PulseReview $pr @($approval) 'wrong'}
Assert-Blocked {Assert-PulseReview $pr @($approval,@{user=$approval.user;state='DISMISSED'}) 'abc'}
Assert-Blocked {Assert-PulseReview $pr @($approval,@{user=@{login='second'};state='CHANGES_REQUESTED'}) 'abc'}
$approval.commit_id='old'
Assert-Blocked {Assert-PulseReview $pr @($approval) 'abc'}
$approval.commit_id='123'
$approval.user.login='author'
Assert-Blocked {Assert-PulseReview $pr @($approval) 'abc'}
$reviewed='280745A28E1B3FCA4FF908001816FAB9E45BD76FD1EF883F580199DAE0662F81'
Assert-PulseReviewedSetup070 '0.7.0' $reviewed
Assert-Blocked {Assert-PulseReviewedSetup070 '0.7.1' $reviewed}
Assert-Blocked {Assert-PulseReviewedSetup070 '0.7.0' ('0'*64)}
Assert-PulseReviewedSetup071 '0.7.1' '68847159AF51DDDEB2083A806B55592EE40B1559C89EF06AB9F9043D35DC74C0'
Assert-Blocked {Assert-PulseReviewedSetup071 '0.7.1' $reviewed}
Assert-Blocked {Assert-PulseReviewedSetup071 '0.7.2' '68847159AF51DDDEB2083A806B55592EE40B1559C89EF06AB9F9043D35DC74C0'}
Assert-PulseReviewedSetup072 '0.7.2' '09C5820AB4E1A1466D215D9038143EC5E05D1F5B60B953BDAAF5F46DC2E9A63D'
Assert-Blocked {Assert-PulseReviewedSetup072 '0.7.2' $reviewed}
Assert-Blocked {Assert-PulseReviewedSetup072 '0.7.3' '09C5820AB4E1A1466D215D9038143EC5E05D1F5B60B953BDAAF5F46DC2E9A63D'}
Assert-PulseReviewedSetup073 '0.7.3' 'CD8AACFB876EF232E84B79DC9F9245A747707BE2D637C9771B770CEF50756DB5'
Assert-Blocked {Assert-PulseReviewedSetup073 '0.7.3' $reviewed}
Assert-Blocked {Assert-PulseReviewedSetup073 '0.7.4' 'CD8AACFB876EF232E84B79DC9F9245A747707BE2D637C9771B770CEF50756DB5'}
Assert-PulseReviewedSetup074 '0.7.4' 'F8FE14C89ABD180A1D80DCBD26CE09F59A6716414F41F69319D06F24B8E52AF6'
Assert-Blocked {Assert-PulseReviewedSetup074 '0.7.4' $reviewed}
Assert-Blocked {Assert-PulseReviewedSetup074 '0.7.5' 'F8FE14C89ABD180A1D80DCBD26CE09F59A6716414F41F69319D06F24B8E52AF6'}
Assert-PulseReviewedSetup080 '0.8.0' '9AEC72B40E2BF86C5958ADBB4385F8649DFA52B6DE1C91E9D911227F21C940BA'
Assert-Blocked {Assert-PulseReviewedSetup080 '0.8.0' $reviewed}
Assert-Blocked {Assert-PulseReviewedSetup080 '0.8.1' '9AEC72B40E2BF86C5958ADBB4385F8649DFA52B6DE1C91E9D911227F21C940BA'}
Write-Host 'Release security gate fixtures passed'
