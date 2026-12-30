<?php

namespace Appwrite\Platform\Modules\Reviews\Services;

use Appwrite\Platform\Modules\Reviews\Http\Authors\XList as ListAuthors;
use Appwrite\Platform\Modules\Reviews\Http\Categories\XList as ListCategories;
use Appwrite\Platform\Modules\Reviews\Http\Installations\Update as UpdateInstallation;
use Appwrite\Platform\Modules\Reviews\Http\Learnings\Delete as DeleteLearning;
use Appwrite\Platform\Modules\Reviews\Http\Learnings\XList as ListLearnings;
use Appwrite\Platform\Modules\Reviews\Http\Repositories\Create as CreateRepository;
use Appwrite\Platform\Modules\Reviews\Http\Repositories\Delete as DeleteRepository;
use Appwrite\Platform\Modules\Reviews\Http\Repositories\Learnings\Create as CreateRepositoryLearning;
use Appwrite\Platform\Modules\Reviews\Http\Repositories\Learnings\XList as ListRepositoryLearnings;
use Appwrite\Platform\Modules\Reviews\Http\Repositories\Pulls\Findings\Status\Update as UpdatePullFindingsStatus;
use Appwrite\Platform\Modules\Reviews\Http\Repositories\Pulls\Findings\XList as ListPullFindings;
use Appwrite\Platform\Modules\Reviews\Http\Repositories\Pulls\Reviews\XList as ListPullReviews;
use Appwrite\Platform\Modules\Reviews\Http\Repositories\Strength\Update as UpdateRepositoryStrength;
use Appwrite\Platform\Modules\Reviews\Http\Repositories\Tokens\Create as CreateRepositoryToken;
use Appwrite\Platform\Modules\Reviews\Http\Repositories\Usage\Create as CreateRepositoryUsage;
use Appwrite\Platform\Modules\Reviews\Http\Repositories\XList as ListRepositories;
use Appwrite\Platform\Modules\Reviews\Http\Reviews\Events\Create as CreateReviewEvents;
use Appwrite\Platform\Modules\Reviews\Http\Reviews\Events\XList as ListReviewEvents;
use Appwrite\Platform\Modules\Reviews\Http\Reviews\Get as GetReview;
use Appwrite\Platform\Modules\Reviews\Http\Reviews\Status\Update as UpdateReviewStatus;
use Appwrite\Platform\Modules\Reviews\Http\Reviews\Tier\Update as UpdateReviewTier;
use Appwrite\Platform\Modules\Reviews\Http\Reviews\Usage\Create as CreateReviewUsage;
use Appwrite\Platform\Modules\Reviews\Http\Reviews\XList as ListReviews;
use Appwrite\Platform\Modules\Reviews\Http\Summary\Get as GetSummary;
use Utopia\Platform\Service;

class Http extends Service
{
    public function __construct()
    {
        $this->type = Service::TYPE_HTTP;

        $this->addAction('createReviewRepository', CreateRepository::class);
        $this->addAction('listReviewRepositories', ListRepositories::class);
        $this->addAction('updateReviewRepositoryStrength', UpdateRepositoryStrength::class);
        $this->addAction('deleteReviewRepository', DeleteRepository::class);
        $this->addAction('updateReviewInstallation', UpdateInstallation::class);

        $this->addAction('listReviews', ListReviews::class);
        $this->addAction('getReview', GetReview::class);
        $this->addAction('listReviewEvents', ListReviewEvents::class);

        $this->addAction('listReviewAuthors', ListAuthors::class);
        $this->addAction('listReviewCategories', ListCategories::class);
        $this->addAction('getSummary', GetSummary::class);
        $this->addAction('listReviewLearnings', ListLearnings::class);
        $this->addAction('deleteReviewLearning', DeleteLearning::class);

        // Called by the review service, not by projects
        $this->addAction('createRepositoryToken', CreateRepositoryToken::class);
        $this->addAction('updateReviewStatus', UpdateReviewStatus::class);
        $this->addAction('createReviewEvents', CreateReviewEvents::class);
        $this->addAction('createReviewUsage', CreateReviewUsage::class);
        $this->addAction('createRepositoryUsage', CreateRepositoryUsage::class);
        $this->addAction('updateReviewTier', UpdateReviewTier::class);
        $this->addAction('listPullReviews', ListPullReviews::class);
        $this->addAction('listPullFindings', ListPullFindings::class);
        $this->addAction('updatePullFindingsStatus', UpdatePullFindingsStatus::class);
        $this->addAction('listRepositoryLearnings', ListRepositoryLearnings::class);
        $this->addAction('createRepositoryLearning', CreateRepositoryLearning::class);
    }
}
